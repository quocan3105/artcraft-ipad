import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  runApp(const PhotoCraftS8App());
}

class PhotoCraftS8App extends StatelessWidget {
  const PhotoCraftS8App({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'PhotoCraft S8',
      debugShowCheckedModeBanner: false,
      theme: ThemeData.dark().copyWith(
        scaffoldBackgroundColor: const Color(0xFF14161A),
        colorScheme: const ColorScheme.dark(
          primary: Color(0xFF56A8FF),
          secondary: Color(0xFFEB5C44),
          surface: Color(0xFF1C1F26),
        ),
        sliderTheme: const SliderThemeData(
          trackHeight: 3,
          thumbShape: RoundSliderThumbShape(enabledThumbRadius: 7),
        ),
      ),
      home: const PhotoCraftWorkspace(),
    );
  }
}

class PhotoCraftWorkspace extends StatefulWidget {
  const PhotoCraftWorkspace({super.key});

  @override
  State<PhotoCraftWorkspace> createState() => _PhotoCraftWorkspaceState();
}

class _PhotoCraftWorkspaceState extends State<PhotoCraftWorkspace> {
  static const _ch = MethodChannel('com.craftstudio.tabs8.photocraft/engine');
  final GlobalKey _canvasKey = GlobalKey();

  int? _textureId;
  int _tool = 0; // 0 Brush, 1 Eraser, 2 Eyedropper, 3 Hand
  double _brushSize = 26;
  double _brushOpacity = 0.92;
  double _brushHardness = 0.72;
  Color _brushColor = const Color(0xFFEB5C44);
  bool _pressureSize = true;
  bool _pressureOpacity = true;
  bool _tiltShading = true;
  bool _fingerDraw = false;

  bool _lockRot = false;
  bool _lockZoom = false;
  bool _lockFrame = false;

  int _powerProfile = 1; // 0 Eco, 1 Balanced, 2 Turbo
  bool _showRightPanel = true;
  bool _showPerfHud = true;

  String _thermalTier = 'COOL';
  double _headroom = 0.15;
  int _targetFps = 120;
  double _renderScale = 1.0;
  int _threads = 6;
  double _emaFrameMs = 3.2;
  double _zoom = 0.85;
  double _rotDeg = 0.0;
  bool _canUndo = false;
  bool _canRedo = false;
  List<Map<String, dynamic>> _layers = [];

  Timer? _telemetryTimer;

  static const List<Color> _swatches = [
    Color(0xFFEB5C44),
    Color(0xFFFFB74D),
    Color(0xFFFFEE58),
    Color(0xFF66BB6A),
    Color(0xFF26C6DA),
    Color(0xFF56A8FF),
    Color(0xFFAB47BC),
    Color(0xFFF5F5F7),
    Color(0xFF8C93A3),
    Color(0xFF1A1C22),
  ];

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _initVulkanCanvas());
    _telemetryTimer = Timer.periodic(
      const Duration(milliseconds: 500),
      (_) => _pollTelemetry(),
    );
  }

  @override
  void dispose() {
    _telemetryTimer?.cancel();
    super.dispose();
  }

  Future<void> _initVulkanCanvas() async {
    final size = _measureCanvasPx();
    try {
      final id = await _ch.invokeMethod<int>('createCanvas', {
        'width': size.$1,
        'height': size.$2,
      });
      if (mounted && id != null && id >= 0) {
        setState(() => _textureId = id);
        await _syncCanvasRect();
        await _pushBrush();
        await _pollTelemetry();
      }
    } catch (_) {}
  }

  (int, int) _measureCanvasPx() {
    final dpr = MediaQuery.of(context).devicePixelRatio;
    final box = _canvasKey.currentContext?.findRenderObject() as RenderBox?;
    final w = ((box?.size.width ?? 1000) * dpr * _renderScale).round().clamp(128, 3840);
    final h = ((box?.size.height ?? 700) * dpr * _renderScale).round().clamp(128, 2560);
    return (w, h);
  }

  Future<void> _syncCanvasRect() async {
    final box = _canvasKey.currentContext?.findRenderObject() as RenderBox?;
    if (box == null || !box.hasSize) return;
    final dpr = MediaQuery.of(context).devicePixelRatio;
    final topLeft = box.localToGlobal(Offset.zero);
    final l = topLeft.dx * dpr;
    final t = topLeft.dy * dpr;
    final r = (topLeft.dx + box.size.width) * dpr;
    final b = (topLeft.dy + box.size.height) * dpr;
    final targetW = ((r - l) * _renderScale).round().clamp(128, 3840);
    final targetH = ((b - t) * _renderScale).round().clamp(128, 2560);
    try {
      await _ch.invokeMethod('setCanvasRect', {
        'left': l,
        'top': t,
        'right': r,
        'bottom': b,
        'scale': _renderScale,
      });
      await _ch.invokeMethod('resizeCanvas', {'width': targetW, 'height': targetH});
    } catch (_) {}
  }

  Future<void> _pushBrush() async {
    try {
      await _ch.invokeMethod('setBrush', {
        'tool': _tool,
        'size': _brushSize,
        'opacity': _brushOpacity,
        'hardness': _brushHardness,
        'argb': _brushColor.toARGB32(),
        'pressureSize': _pressureSize,
        'pressureOpacity': _pressureOpacity,
        'tiltShading': _tiltShading,
      });
    } catch (_) {}
  }

  Future<void> _pushViewportLocks() async {
    try {
      await _ch.invokeMethod('setViewportLocks', {
        'lockRotation': _lockRot,
        'lockZoom': _lockZoom,
        'lockFrame': _lockFrame,
      });
    } catch (_) {}
  }

  Future<void> _pollTelemetry() async {
    if (_textureId == null) return;
    try {
      final raw = await _ch.invokeMethod<String>('getTelemetry');
      if (raw == null || !mounted) return;
      final map = jsonDecode(raw) as Map<String, dynamic>;
      final newScale = (map['renderScale'] as num?)?.toDouble() ?? 1.0;
      final scaleChanged = (newScale - _renderScale).abs() > 0.04;
      setState(() {
        _thermalTier = (map['thermalTier'] as String?) ?? 'COOL';
        _headroom = (map['headroom'] as num?)?.toDouble() ?? 0.15;
        _targetFps = (map['targetFps'] as num?)?.toInt() ?? 120;
        _renderScale = newScale;
        _threads = (map['threads'] as num?)?.toInt() ?? 6;
        _emaFrameMs = (map['emaFrameMs'] as num?)?.toDouble() ?? 0.0;
        _zoom = (map['zoom'] as num?)?.toDouble() ?? 1.0;
        _rotDeg = (map['rotDeg'] as num?)?.toDouble() ?? 0.0;
        _canUndo = (map['canUndo'] as bool?) ?? false;
        _canRedo = (map['canRedo'] as bool?) ?? false;
        final picked = (map['pickedArgb'] as num?)?.toInt() ?? 0;
        if (_tool == 2 && picked != 0) {
          _brushColor = Color(picked);
        }
        final rawLayers = map['layers'] as List<dynamic>? ?? [];
        _layers = rawLayers.cast<Map<String, dynamic>>();
      });
      if (scaleChanged) {
        await _syncCanvasRect();
      }
    } catch (_) {}
  }

  Future<void> _layerOp(int action, {int index = 0, double value = 1.0, String name = 'Layer'}) async {
    try {
      final raw = await _ch.invokeMethod<String>('layerAction', {
        'action': action,
        'index': index,
        'value': value,
        'name': name,
      });
      if (raw != null && mounted) {
        setState(() => _layers = (jsonDecode(raw) as List<dynamic>).cast<Map<String, dynamic>>());
      }
    } catch (_) {}
  }

  Color _thermalBadgeColor() {
    switch (_thermalTier) {
      case 'WARM':
        return const Color(0xFFFFB74D);
      case 'HOT':
        return const Color(0xFFFF7043);
      case 'CRITICAL':
        return const Color(0xFFEF5350);
      default:
        return const Color(0xFF4CAF50);
    }
  }

  @override
  Widget build(BuildContext context) {
    WidgetsBinding.instance.addPostFrameCallback((_) => _syncCanvasRect());
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            _buildTopBar(),
            Expanded(
              child: Row(
                children: [
                  _buildLeftToolRail(),
                  Expanded(child: _buildCanvasStage()),
                  if (_showRightPanel) _buildRightInspector(),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildTopBar() {
    return Container(
      height: 46,
      padding: const EdgeInsets.symmetric(horizontal: 10),
      decoration: const BoxDecoration(
        color: Color(0xFF1A1D24),
        border: Border(bottom: BorderSide(color: Color(0xFF2B303B))),
      ),
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Row(
          children: [
            const Icon(Icons.brush_rounded, size: 18, color: Color(0xFF56A8FF)),
            const SizedBox(width: 6),
            const Text('PhotoCraft S8', style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13)),
            const SizedBox(width: 10),
            _iconBtn(Icons.undo_rounded, 'Undo', _canUndo ? () => _ch.invokeMethod('undo') : null),
            _iconBtn(Icons.redo_rounded, 'Redo', _canRedo ? () => _ch.invokeMethod('redo') : null),
            _iconBtn(Icons.center_focus_strong_rounded, 'Fit', () => _ch.invokeMethod('resetViewport')),
            const VerticalDivider(width: 16, indent: 10, endIndent: 10),
            _chipBtn(Icons.folder_open_rounded, 'Mở ảnh', () => _ch.invokeMethod('importImageSaf')),
            const SizedBox(width: 6),
            _chipBtn(Icons.save_alt_rounded, 'Xuất PNG', () async {
              final ok = await _ch.invokeMethod<bool>('exportPngSaf');
              if (mounted && ok == true) {
                ScaffoldMessenger.of(context).showSnackBar(
                  const SnackBar(content: Text('Đã xuất PNG chất lượng gốc qua SAF'), duration: Duration(seconds: 2)),
                );
              }
            }),
            const SizedBox(width: 16),
            // Thermal profile selector (Eco 60Hz / Balanced Auto / Turbo 120Hz)
            SegmentedButton<int>(
              segments: const [
                ButtonSegment(value: 0, label: Text('Eco', style: TextStyle(fontSize: 11))),
                ButtonSegment(value: 1, label: Text('Auto', style: TextStyle(fontSize: 11))),
                ButtonSegment(value: 2, label: Text('120Hz', style: TextStyle(fontSize: 11))),
              ],
              selected: {_powerProfile},
              showSelectedIcon: false,
              style: const ButtonStyle(visualDensity: VisualDensity.compact),
              onSelectionChanged: (s) {
                setState(() => _powerProfile = s.first);
                _ch.invokeMethod('setPowerProfile', {'profile': _powerProfile});
              },
            ),
            const SizedBox(width: 8),
            _iconBtn(
              Icons.speed_rounded,
              'Perf/Thermal HUD',
              () => setState(() => _showPerfHud = !_showPerfHud),
              active: _showPerfHud,
            ),
            _iconBtn(
              Icons.layers_rounded,
              'Panels',
              () => setState(() => _showRightPanel = !_showRightPanel),
              active: _showRightPanel,
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildLeftToolRail() {
    return Container(
      width: 54,
      decoration: const BoxDecoration(
        color: Color(0xFF181B21),
        border: Border(right: BorderSide(color: Color(0xFF2B303B))),
      ),
      child: Column(
        children: [
          const SizedBox(height: 8),
          _toolTile(0, Icons.brush_rounded, 'Brush (B)'),
          _toolTile(1, Icons.auto_fix_normal_rounded, 'Eraser (E)'),
          _toolTile(2, Icons.colorize_rounded, 'Pick (I)'),
          _toolTile(3, Icons.pan_tool_alt_rounded, 'Hand (H)'),
          const Divider(height: 18),
          Tooltip(
            message: _fingerDraw ? 'Vẽ ngón tay: BẬT' : 'Chỉ S Pen (Chống chạm lòng bàn tay)',
            child: IconButton(
              icon: Icon(
                _fingerDraw ? Icons.touch_app_rounded : Icons.edit_rounded,
                size: 20,
                color: _fingerDraw ? const Color(0xFFFFB74D) : const Color(0xFF4CAF50),
              ),
              onPressed: () {
                setState(() => _fingerDraw = !_fingerDraw);
                _ch.invokeMethod('setInputOptions', {'fingerDraw': _fingerDraw});
              },
            ),
          ),
          const Spacer(),
          Container(
            width: 28,
            height: 28,
            margin: const EdgeInsets.only(bottom: 12),
            decoration: BoxDecoration(
              color: _brushColor,
              shape: BoxShape.circle,
              border: Border.all(color: Colors.white70, width: 2),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildCanvasStage() {
    return Stack(
      children: [
        Positioned.fill(
          child: Container(
            key: _canvasKey,
            color: const Color(0xFF181A1F),
            child: _textureId == null
                ? const Center(child: Text('Đang khởi tạo Vulkan Adreno 730...', style: TextStyle(color: Colors.white54)))
                : Texture(textureId: _textureId!, filterQuality: FilterQuality.medium),
          ),
        ),
        if (_showPerfHud)
          Positioned(
            top: 10,
            left: 10,
            child: IgnorePointer(
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
                decoration: BoxDecoration(
                  color: const Color(0xCC14161A),
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: _thermalBadgeColor().withValues(alpha: 0.6)),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(
                      width: 8,
                      height: 8,
                      decoration: BoxDecoration(color: _thermalBadgeColor(), shape: BoxShape.circle),
                    ),
                    const SizedBox(width: 6),
                    Text(
                      'VULKAN · $_thermalTier (${(_headroom * 100).round()}%) · '
                      '${_targetFps}Hz · ${_emaFrameMs.toStringAsFixed(1)}ms · '
                      '${(_renderScale * 100).round()}% · ${_threads}T · '
                      '${(_zoom * 100).round()}% · ${_rotDeg.round()}°',
                      style: const TextStyle(fontSize: 11, fontFamily: 'monospace', color: Colors.white70),
                    ),
                  ],
                ),
              ),
            ),
          ),
        // Bottom-left floating Viewport Lock pill (S Pen tablet ergonomics)
        Positioned(
          left: 10,
          bottom: 10,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
            decoration: BoxDecoration(
              color: const Color(0xDD1A1D24),
              borderRadius: BorderRadius.circular(20),
              border: Border.all(color: const Color(0xFF333946)),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                _lockPill('Góc', _lockRot, () {
                  setState(() => _lockRot = !_lockRot);
                  _pushViewportLocks();
                }),
                _lockPill('Zoom', _lockZoom, () {
                  setState(() => _lockZoom = !_lockZoom);
                  _pushViewportLocks();
                }),
                _lockPill('Khung', _lockFrame, () {
                  setState(() => _lockFrame = !_lockFrame);
                  _pushViewportLocks();
                }),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildRightInspector() {
    return Container(
      width: 268,
      decoration: const BoxDecoration(
        color: Color(0xFF181B21),
        border: Border(left: BorderSide(color: Color(0xFF2B303B))),
      ),
      child: ListView(
        padding: const EdgeInsets.all(10),
        children: [
          const Text('BÚT S PEN & CỌ VẼ', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
          const SizedBox(height: 6),
          _sliderRow('Cỡ cọ', '${_brushSize.round()} px', _brushSize, 2, 220, (v) {
            setState(() => _brushSize = v);
            _pushBrush();
          }),
          _sliderRow('Độ mờ', '${(_brushOpacity * 100).round()}%', _brushOpacity, 0.05, 1.0, (v) {
            setState(() => _brushOpacity = v);
            _pushBrush();
          }),
          _sliderRow('Độ cứng', '${(_brushHardness * 100).round()}%', _brushHardness, 0.05, 0.99, (v) {
            setState(() => _brushHardness = v);
            _pushBrush();
          }),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              FilterChip(
                label: const Text('Lực→Cỡ', style: TextStyle(fontSize: 11)),
                selected: _pressureSize,
                visualDensity: VisualDensity.compact,
                onSelected: (v) {
                  setState(() => _pressureSize = v);
                  _pushBrush();
                },
              ),
              FilterChip(
                label: const Text('Lực→Mờ', style: TextStyle(fontSize: 11)),
                selected: _pressureOpacity,
                visualDensity: VisualDensity.compact,
                onSelected: (v) {
                  setState(() => _pressureOpacity = v);
                  _pushBrush();
                },
              ),
              FilterChip(
                label: const Text('Nghiêng', style: TextStyle(fontSize: 11)),
                selected: _tiltShading,
                visualDensity: VisualDensity.compact,
                onSelected: (v) {
                  setState(() => _tiltShading = v);
                  _pushBrush();
                },
              ),
            ],
          ),
          const SizedBox(height: 10),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: _swatches.map((c) {
              final sel = c.toARGB32() == _brushColor.toARGB32();
              return GestureDetector(
                onTap: () {
                  setState(() => _brushColor = c);
                  _pushBrush();
                },
                child: Container(
                  width: 24,
                  height: 24,
                  decoration: BoxDecoration(
                    color: c,
                    borderRadius: BorderRadius.circular(6),
                    border: Border.all(color: sel ? Colors.white : Colors.white24, width: sel ? 2 : 1),
                  ),
                ),
              );
            }).toList(),
          ),
          const Divider(height: 22),
          Row(
            children: [
              const Text('LAYERS', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
              const Spacer(),
              IconButton(
                icon: const Icon(Icons.add_rounded, size: 18),
                visualDensity: VisualDensity.compact,
                onPressed: () => _layerOp(0, name: 'Layer ${_layers.length + 1}'),
              ),
              IconButton(
                icon: const Icon(Icons.cleaning_services_rounded, size: 16),
                visualDensity: VisualDensity.compact,
                onPressed: () => _layerOp(6),
              ),
              IconButton(
                icon: const Icon(Icons.delete_outline_rounded, size: 18),
                visualDensity: VisualDensity.compact,
                onPressed: () => _layerOp(1),
              ),
            ],
          ),
          ..._layers.reversed.map((l) {
            final idx = (l['index'] as num).toInt();
            final active = l['active'] == true;
            final vis = l['visible'] == true;
            final op = (l['opacity'] as num).toDouble();
            return Container(
              margin: const EdgeInsets.only(bottom: 6),
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
              decoration: BoxDecoration(
                color: active ? const Color(0xFF26354A) : const Color(0xFF20242D),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(color: active ? const Color(0xFF56A8FF) : Colors.transparent),
              ),
              child: Column(
                children: [
                  Row(
                    children: [
                      GestureDetector(
                        onTap: () => _layerOp(3, index: idx, value: vis ? 0.0 : 1.0),
                        child: Icon(
                          vis ? Icons.visibility_rounded : Icons.visibility_off_rounded,
                          size: 16,
                          color: vis ? Colors.white70 : Colors.white24,
                        ),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: GestureDetector(
                          onTap: () => _layerOp(2, index: idx),
                          child: Text(
                            l['name'] as String? ?? 'Layer',
                            style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w500),
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                      ),
                      Text('${(op * 100).round()}%', style: const TextStyle(fontSize: 11, color: Colors.white54)),
                    ],
                  ),
                  if (active)
                    Slider(
                      value: op.clamp(0.0, 1.0),
                      onChanged: (v) => _layerOp(4, index: idx, value: v),
                    ),
                ],
              ),
            );
          }),
        ],
      ),
    );
  }

  Widget _toolTile(int id, IconData icon, String tip) {
    final sel = _tool == id;
    return Tooltip(
      message: tip,
      child: InkWell(
        onTap: () {
          setState(() => _tool = id);
          _pushBrush();
        },
        borderRadius: BorderRadius.circular(8),
        child: Container(
          width: 40,
          height: 40,
          margin: const EdgeInsets.symmetric(vertical: 3),
          decoration: BoxDecoration(
            color: sel ? const Color(0xFF284266) : Colors.transparent,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: sel ? const Color(0xFF56A8FF) : Colors.transparent),
          ),
          child: Icon(icon, size: 20, color: sel ? Colors.white : Colors.white60),
        ),
      ),
    );
  }

  Widget _iconBtn(IconData icon, String tip, VoidCallback? onTap, {bool active = false}) {
    return Tooltip(
      message: tip,
      child: IconButton(
        icon: Icon(icon, size: 19, color: active ? const Color(0xFF56A8FF) : null),
        visualDensity: VisualDensity.compact,
        onPressed: onTap,
      ),
    );
  }

  Widget _chipBtn(IconData icon, String label, VoidCallback onTap) {
    return TextButton.icon(
      onPressed: onTap,
      icon: Icon(icon, size: 16),
      label: Text(label, style: const TextStyle(fontSize: 12)),
      style: TextButton.styleFrom(
        backgroundColor: const Color(0xFF242833),
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        minimumSize: Size.zero,
      ),
    );
  }

  Widget _lockPill(String label, bool locked, VoidCallback onTap) {
    return GestureDetector(
      onTap: onTap,
      child: Container(
        margin: const EdgeInsets.symmetric(horizontal: 3),
        padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
        decoration: BoxDecoration(
          color: locked ? const Color(0xFF2F5B9E) : Colors.transparent,
          borderRadius: BorderRadius.circular(14),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(locked ? Icons.lock_rounded : Icons.lock_open_rounded, size: 12),
            const SizedBox(width: 4),
            Text(label, style: const TextStyle(fontSize: 11)),
          ],
        ),
      ),
    );
  }

  Widget _sliderRow(String label, String val, double cur, double min, double max, ValueChanged<double> onChanged) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Text(label, style: const TextStyle(fontSize: 12, color: Colors.white70)),
            const Spacer(),
            Text(val, style: const TextStyle(fontSize: 11, fontFamily: 'monospace', color: Colors.white54)),
          ],
        ),
        Slider(value: cur.clamp(min, max), min: min, max: max, onChanged: onChanged),
      ],
    );
  }
}
