import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  runApp(const VectorCraftS8App());
}

class VectorCraftS8App extends StatelessWidget {
  const VectorCraftS8App({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'VectorCraft S8',
      debugShowCheckedModeBanner: false,
      theme: ThemeData.dark().copyWith(
        scaffoldBackgroundColor: const Color(0xFF14161B),
        colorScheme: const ColorScheme.dark(
          primary: Color(0xFFFF9F43),
          secondary: Color(0xFF54A0FF),
          surface: Color(0xFF1C1F27),
        ),
        sliderTheme: const SliderThemeData(
          trackHeight: 3,
          thumbShape: RoundSliderThumbShape(enabledThumbRadius: 7),
        ),
      ),
      home: const VectorCraftWorkspace(),
    );
  }
}

class VectorCraftWorkspace extends StatefulWidget {
  const VectorCraftWorkspace({super.key});

  @override
  State<VectorCraftWorkspace> createState() => _VectorCraftWorkspaceState();
}

class _VectorCraftWorkspaceState extends State<VectorCraftWorkspace> {
  static const _ch = MethodChannel('com.craftstudio.tabs8.vectorcraft/engine');
  final GlobalKey _canvasKey = GlobalKey();

  int? _textureId;
  int _tool = 2; // 0 Select, 1 Pen, 2 Pencil, 3 Rect, 4 Ellipse, 5 Star, 6 Hand
  bool _fillEnabled = true;
  Color _fillColor = const Color(0xE656B2FF);
  bool _strokeEnabled = true;
  Color _strokeColor = const Color(0xFF1A1E28);
  double _strokeWidth = 6.0;

  bool _lockRot = false;
  bool _lockZoom = false;
  bool _lockFrame = false;
  int _powerProfile = 1;
  bool _showPanel = true;
  bool _showHud = true;

  String _thermalTier = 'COOL';
  double _headroom = 0.14;
  int _targetFps = 120;
  double _renderScale = 1.0;
  double _emaFrameMs = 2.0;
  int _shapes = 3;
  int _tris = 0;
  double _zoom = 0.72;
  double _rotDeg = 0.0;

  Timer? _telemetryTimer;

  static const _swatches = [
    Color(0xFF3B8EF5),
    Color(0xFFF56B47),
    Color(0xFFFAC738),
    Color(0xFF4CD97B),
    Color(0xFF9B59B6),
    Color(0xFF1ABC9C),
    Color(0xFFFFFFFF),
    Color(0xFF1A1E28),
  ];

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _initCanvas());
    _telemetryTimer = Timer.periodic(const Duration(milliseconds: 500), (_) => _pollTelemetry());
  }

  @override
  void dispose() {
    _telemetryTimer?.cancel();
    super.dispose();
  }

  Future<void> _initCanvas() async {
    final s = _measurePx();
    try {
      final id = await _ch.invokeMethod<int>('createCanvas', {'width': s.$1, 'height': s.$2});
      if (mounted && id != null && id >= 0) {
        setState(() => _textureId = id);
        await _syncRect();
        await _pushStyle();
        await _pollTelemetry();
      }
    } catch (_) {}
  }

  (int, int) _measurePx() {
    final dpr = MediaQuery.of(context).devicePixelRatio;
    final box = _canvasKey.currentContext?.findRenderObject() as RenderBox?;
    final w = ((box?.size.width ?? 1000) * dpr * _renderScale).round().clamp(128, 3840);
    final h = ((box?.size.height ?? 700) * dpr * _renderScale).round().clamp(128, 2560);
    return (w, h);
  }

  Future<void> _syncRect() async {
    final box = _canvasKey.currentContext?.findRenderObject() as RenderBox?;
    if (box == null || !box.hasSize) return;
    final dpr = MediaQuery.of(context).devicePixelRatio;
    final tl = box.localToGlobal(Offset.zero);
    final l = tl.dx * dpr;
    final t = tl.dy * dpr;
    final r = (tl.dx + box.size.width) * dpr;
    final b = (tl.dy + box.size.height) * dpr;
    final tw = ((r - l) * _renderScale).round().clamp(128, 3840);
    final th = ((b - t) * _renderScale).round().clamp(128, 2560);
    try {
      await _ch.invokeMethod('setCanvasRect', {'left': l, 'top': t, 'right': r, 'bottom': b, 'scale': _renderScale});
      await _ch.invokeMethod('resizeCanvas', {'width': tw, 'height': th});
    } catch (_) {}
  }

  Future<void> _pushStyle() async {
    try {
      await _ch.invokeMethod('setStyle', {
        'tool': _tool,
        'fillEnabled': _fillEnabled,
        'fillArgb': _fillColor.toARGB32(),
        'strokeEnabled': _strokeEnabled,
        'strokeArgb': _strokeColor.toARGB32(),
        'strokeWidth': _strokeWidth,
      });
    } catch (_) {}
  }

  Future<void> _pollTelemetry() async {
    if (_textureId == null) return;
    try {
      final raw = await _ch.invokeMethod<String>('getTelemetry');
      if (raw == null || !mounted) return;
      final m = jsonDecode(raw) as Map<String, dynamic>;
      final ns = (m['renderScale'] as num?)?.toDouble() ?? 1.0;
      final changed = (ns - _renderScale).abs() > 0.04;
      setState(() {
        _thermalTier = (m['thermalTier'] as String?) ?? 'COOL';
        _headroom = (m['headroom'] as num?)?.toDouble() ?? 0.14;
        _targetFps = (m['targetFps'] as num?)?.toInt() ?? 120;
        _renderScale = ns;
        _emaFrameMs = (m['emaFrameMs'] as num?)?.toDouble() ?? 0.0;
        _shapes = (m['shapes'] as num?)?.toInt() ?? 0;
        _tris = (m['tris'] as num?)?.toInt() ?? 0;
        _zoom = (m['zoom'] as num?)?.toDouble() ?? 1.0;
        _rotDeg = (m['rotDeg'] as num?)?.toDouble() ?? 0.0;
      });
      if (changed) await _syncRect();
    } catch (_) {}
  }

  Color _thermalColor() {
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
    WidgetsBinding.instance.addPostFrameCallback((_) => _syncRect());
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            _buildTopBar(),
            Expanded(
              child: Row(
                children: [
                  _buildLeftRail(),
                  Expanded(child: _buildCanvas()),
                  if (_showPanel) _buildInspector(),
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
            const Icon(Icons.draw_rounded, size: 18, color: Color(0xFFFF9F43)),
            const SizedBox(width: 6),
            const Text('VectorCraft S8', style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13)),
            const SizedBox(width: 10),
            IconButton(tooltip: 'Undo', icon: const Icon(Icons.undo_rounded, size: 18), onPressed: () => _ch.invokeMethod('command', {'cmd': 0})),
            IconButton(tooltip: 'Redo', icon: const Icon(Icons.redo_rounded, size: 18), onPressed: () => _ch.invokeMethod('command', {'cmd': 1})),
            IconButton(tooltip: 'Delete', icon: const Icon(Icons.delete_outline_rounded, size: 18), onPressed: () => _ch.invokeMethod('command', {'cmd': 2})),
            IconButton(tooltip: 'Fit Artboard', icon: const Icon(Icons.center_focus_strong_rounded, size: 18), onPressed: () => _ch.invokeMethod('command', {'cmd': 3})),
            if (_tool == 1)
              TextButton.icon(
                onPressed: () => _ch.invokeMethod('command', {'cmd': 4}),
                icon: const Icon(Icons.check_rounded, size: 15),
                label: const Text('Đóng Path', style: TextStyle(fontSize: 12)),
              ),
            const SizedBox(width: 6),
            TextButton.icon(
              onPressed: () async {
                final ok = await _ch.invokeMethod<bool>('exportSvgSaf');
                if (mounted && ok == true) {
                  ScaffoldMessenger.of(context).showSnackBar(
                    const SnackBar(content: Text('Đã xuất vector SVG chuẩn qua SAF'), duration: Duration(seconds: 2)),
                  );
                }
              },
              icon: const Icon(Icons.save_alt_rounded, size: 15),
              label: const Text('Xuất SVG', style: TextStyle(fontSize: 12)),
              style: TextButton.styleFrom(backgroundColor: const Color(0xFF242833), padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6)),
            ),
            const SizedBox(width: 16),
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
            IconButton(
              icon: Icon(Icons.speed_rounded, size: 18, color: _showHud ? const Color(0xFFFF9F43) : null),
              onPressed: () => setState(() => _showHud = !_showHud),
            ),
            IconButton(
              icon: Icon(Icons.tune_rounded, size: 18, color: _showPanel ? const Color(0xFFFF9F43) : null),
              onPressed: () => setState(() => _showPanel = !_showPanel),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildLeftRail() {
    return Container(
      width: 54,
      decoration: const BoxDecoration(
        color: Color(0xFF181B21),
        border: Border(right: BorderSide(color: Color(0xFF2B303B))),
      ),
      child: Column(
        children: [
          const SizedBox(height: 8),
          _toolBtn(0, Icons.near_me_rounded, 'Select (V)'),
          _toolBtn(1, Icons.timeline_rounded, 'Pen Path (P)'),
          _toolBtn(2, Icons.gesture_rounded, 'Pencil Freehand (N)'),
          _toolBtn(3, Icons.crop_square_rounded, 'Rectangle (R)'),
          _toolBtn(4, Icons.circle_outlined, 'Ellipse (O)'),
          _toolBtn(5, Icons.star_outline_rounded, 'Star (S)'),
          _toolBtn(6, Icons.pan_tool_alt_rounded, 'Hand (H)'),
        ],
      ),
    );
  }

  Widget _buildCanvas() {
    return Stack(
      children: [
        Positioned.fill(
          child: Container(
            key: _canvasKey,
            color: const Color(0xFF17191E),
            child: _textureId == null
                ? const Center(child: Text('Đang khởi tạo Lyon + Vulkan GPU...', style: TextStyle(color: Colors.white54)))
                : Texture(textureId: _textureId!, filterQuality: FilterQuality.medium),
          ),
        ),
        if (_showHud)
          Positioned(
            top: 10,
            left: 10,
            child: IgnorePointer(
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
                decoration: BoxDecoration(
                  color: const Color(0xCC14161B),
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: _thermalColor().withValues(alpha: 0.6)),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(width: 8, height: 8, decoration: BoxDecoration(color: _thermalColor(), shape: BoxShape.circle)),
                    const SizedBox(width: 6),
                    Text(
                      'LYON VULKAN · $_thermalTier (${(_headroom * 100).round()}%) · '
                      '${_targetFps}Hz · ${_emaFrameMs.toStringAsFixed(1)}ms · '
                      '$_shapes shapes · $_tris tris · ${(_zoom * 100).round()}% · ${_rotDeg.round()}°',
                      style: const TextStyle(fontSize: 11, fontFamily: 'monospace', color: Colors.white70),
                    ),
                  ],
                ),
              ),
            ),
          ),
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
                  _ch.invokeMethod('setViewportLocks', {'lockRotation': _lockRot, 'lockZoom': _lockZoom, 'lockFrame': _lockFrame});
                }),
                _lockPill('Zoom', _lockZoom, () {
                  setState(() => _lockZoom = !_lockZoom);
                  _ch.invokeMethod('setViewportLocks', {'lockRotation': _lockRot, 'lockZoom': _lockZoom, 'lockFrame': _lockFrame});
                }),
                _lockPill('Khung', _lockFrame, () {
                  setState(() => _lockFrame = !_lockFrame);
                  _ch.invokeMethod('setViewportLocks', {'lockRotation': _lockRot, 'lockZoom': _lockZoom, 'lockFrame': _lockFrame});
                }),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildInspector() {
    return Container(
      width: 260,
      decoration: const BoxDecoration(
        color: Color(0xFF181B21),
        border: Border(left: BorderSide(color: Color(0xFF2B303B))),
      ),
      child: ListView(
        padding: const EdgeInsets.all(12),
        children: [
          const Text('APPEARANCE (FILL & STROKE)', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
          Row(
            children: [
              const Text('Fill', style: TextStyle(fontSize: 13)),
              const Spacer(),
              Switch(
                value: _fillEnabled,
                onChanged: (v) {
                  setState(() => _fillEnabled = v);
                  _pushStyle();
                },
              ),
            ],
          ),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: _swatches.map((c) => _swatch(c, _fillColor, () {
              setState(() => _fillColor = c);
              _pushStyle();
            })).toList(),
          ),
          const Divider(height: 22),
          Row(
            children: [
              const Text('Stroke', style: TextStyle(fontSize: 13)),
              const Spacer(),
              Switch(
                value: _strokeEnabled,
                onChanged: (v) {
                  setState(() => _strokeEnabled = v);
                  _pushStyle();
                },
              ),
            ],
          ),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: _swatches.map((c) => _swatch(c, _strokeColor, () {
              setState(() => _strokeColor = c);
              _pushStyle();
            })).toList(),
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              const Text('Độ dày nét', style: TextStyle(fontSize: 12, color: Colors.white70)),
              const Spacer(),
              Text('${_strokeWidth.toStringAsFixed(1)} pt', style: const TextStyle(fontSize: 11, fontFamily: 'monospace')),
            ],
          ),
          Slider(
            value: _strokeWidth,
            min: 1,
            max: 48,
            onChanged: (v) {
              setState(() => _strokeWidth = v);
              _pushStyle();
            },
          ),
          const Divider(height: 24),
          const Text(
            'Mẹo S Pen:\n• Hover hiện tâm ngắm độ chính xác cao\n• Công cụ Pen: bấm nút hông để đóng Path\n• 2 ngón tay để phóng to tới 6400% không vỡ nét',
            style: TextStyle(fontSize: 11, color: Colors.white54, height: 1.5),
          ),
        ],
      ),
    );
  }

  Widget _swatch(Color c, Color current, VoidCallback onTap) {
    final sel = c.toARGB32() == current.toARGB32();
    return GestureDetector(
      onTap: onTap,
      child: Container(
        width: 26,
        height: 26,
        decoration: BoxDecoration(
          color: c,
          borderRadius: BorderRadius.circular(6),
          border: Border.all(color: sel ? Colors.white : Colors.white24, width: sel ? 2 : 1),
        ),
      ),
    );
  }

  Widget _toolBtn(int id, IconData icon, String tip) {
    final sel = _tool == id;
    return Tooltip(
      message: tip,
      child: InkWell(
        onTap: () {
          setState(() => _tool = id);
          _pushStyle();
        },
        borderRadius: BorderRadius.circular(8),
        child: Container(
          width: 40,
          height: 40,
          margin: const EdgeInsets.symmetric(vertical: 3),
          decoration: BoxDecoration(
            color: sel ? const Color(0xFF42311D) : Colors.transparent,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: sel ? const Color(0xFFFF9F43) : Colors.transparent),
          ),
          child: Icon(icon, size: 20, color: sel ? Colors.white : Colors.white60),
        ),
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
          color: locked ? const Color(0xFF8C5318) : Colors.transparent,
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
}
