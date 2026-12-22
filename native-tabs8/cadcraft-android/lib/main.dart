import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  runApp(const CadCraftS8App());
}

class CadCraftS8App extends StatelessWidget {
  const CadCraftS8App({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'CADCraft S8',
      debugShowCheckedModeBanner: false,
      theme: ThemeData.dark().copyWith(
        scaffoldBackgroundColor: const Color(0xFF101319),
        colorScheme: const ColorScheme.dark(
          primary: Color(0xFF38D9A9),
          secondary: Color(0xFF56A8FF),
          surface: Color(0xFF171B24),
        ),
      ),
      home: const CadCraftWorkspace(),
    );
  }
}

class CadCraftWorkspace extends StatefulWidget {
  const CadCraftWorkspace({super.key});

  @override
  State<CadCraftWorkspace> createState() => _CadCraftWorkspaceState();
}

class _CadCraftWorkspaceState extends State<CadCraftWorkspace> {
  static const _ch = MethodChannel('com.craftstudio.tabs8.cadcraft/engine');
  final GlobalKey _canvasKey = GlobalKey();
  final TextEditingController _cmdCtrl = TextEditingController();

  int? _textureId;
  int _tool = 0; // 0 Line, 1 PLine, 2 Circle, 3 Rect, 4 Measure, 5 Erase, 6 Pan
  bool _osnap = true;
  bool _ortho = false;
  bool _gridSnap = true;
  bool _lockZoom = false;
  bool _lockFrame = false;

  int _powerProfile = 1;
  bool _showPanel = true;
  bool _showHud = true;

  String _thermalTier = 'COOL';
  double _headroom = 0.10;
  int _targetFps = 120;
  double _renderScale = 1.0;
  double _emaFrameMs = 1.2;
  int _entities = 8;
  double _cx = 0.0, _cy = 0.0;
  String _status = 'Ready — LINE';
  List<Map<String, dynamic>> _layers = [];

  Timer? _telemetryTimer;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _initCanvas());
    _telemetryTimer = Timer.periodic(const Duration(milliseconds: 400), (_) => _pollTelemetry());
  }

  @override
  void dispose() {
    _telemetryTimer?.cancel();
    _cmdCtrl.dispose();
    super.dispose();
  }

  Future<void> _initCanvas() async {
    final s = _measurePx();
    try {
      final id = await _ch.invokeMethod<int>('createCanvas', {'width': s.$1, 'height': s.$2});
      if (mounted && id != null && id >= 0) {
        setState(() => _textureId = id);
        await _syncRect();
        await _pushOptions();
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

  Future<void> _pushOptions() async {
    try {
      await _ch.invokeMethod('setDraftingOptions', {
        'tool': _tool,
        'osnap': _osnap,
        'ortho': _ortho,
        'gridSnap': _gridSnap,
      });
    } catch (_) {}
  }

  Future<void> _runCmd(String cmd) async {
    try {
      final reply = await _ch.invokeMethod<String>('execCommand', {'cmd': cmd});
      if (mounted && reply != null) setState(() => _status = reply);
      _cmdCtrl.clear();
      await _pollTelemetry();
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
        _headroom = (m['headroom'] as num?)?.toDouble() ?? 0.10;
        _targetFps = (m['targetFps'] as num?)?.toInt() ?? 120;
        _renderScale = ns;
        _emaFrameMs = (m['emaFrameMs'] as num?)?.toDouble() ?? 0.0;
        _entities = (m['entities'] as num?)?.toInt() ?? 0;
        _cx = (m['cx'] as num?)?.toDouble() ?? 0.0;
        _cy = (m['cy'] as num?)?.toDouble() ?? 0.0;
        _osnap = (m['osnap'] as bool?) ?? _osnap;
        _ortho = (m['ortho'] as bool?) ?? _ortho;
        _gridSnap = (m['grid'] as bool?) ?? _gridSnap;
        _status = (m['status'] as String?) ?? _status;
        _layers = ((m['layers'] as List?) ?? []).cast<Map<String, dynamic>>();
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
                  Expanded(child: _buildViewport()),
                  if (_showPanel) _buildLayersPanel(),
                ],
              ),
            ),
            _buildCommandBar(),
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
        color: Color(0xFF151922),
        border: Border(bottom: BorderSide(color: Color(0xFF282E3A))),
      ),
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Row(
          children: [
            const Icon(Icons.architecture_rounded, size: 18, color: Color(0xFF38D9A9)),
            const SizedBox(width: 6),
            const Text('CADCraft S8', style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13)),
            const SizedBox(width: 10),
            IconButton(tooltip: 'Undo (U)', icon: const Icon(Icons.undo_rounded, size: 18), onPressed: () => _runCmd('U')),
            IconButton(tooltip: 'Redo', icon: const Icon(Icons.redo_rounded, size: 18), onPressed: () => _runCmd('REDO')),
            IconButton(tooltip: 'Zoom Extents (Z)', icon: const Icon(Icons.center_focus_strong_rounded, size: 18), onPressed: () => _runCmd('Z')),
            _snapToggle('OSNAP', _osnap, () {
              setState(() => _osnap = !_osnap);
              _pushOptions();
            }),
            _snapToggle('ORTHO', _ortho, () {
              setState(() => _ortho = !_ortho);
              _pushOptions();
            }),
            _snapToggle('GRID', _gridSnap, () {
              setState(() => _gridSnap = !_gridSnap);
              _pushOptions();
            }),
            const SizedBox(width: 6),
            TextButton.icon(
              onPressed: () => _ch.invokeMethod('importDxfSaf'),
              icon: const Icon(Icons.folder_open_rounded, size: 15),
              label: const Text('Mở DXF', style: TextStyle(fontSize: 12)),
              style: TextButton.styleFrom(backgroundColor: const Color(0xFF202633), padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 5)),
            ),
            const SizedBox(width: 4),
            TextButton.icon(
              onPressed: () async {
                final ok = await _ch.invokeMethod<bool>('exportDxfSaf');
                if (mounted && ok == true) {
                  ScaffoldMessenger.of(context).showSnackBar(
                    const SnackBar(content: Text('Đã xuất bản vẽ DXF R12 qua SAF'), duration: Duration(seconds: 2)),
                  );
                }
              },
              icon: const Icon(Icons.save_alt_rounded, size: 15),
              label: const Text('Xuất DXF', style: TextStyle(fontSize: 12)),
              style: TextButton.styleFrom(backgroundColor: const Color(0xFF202633), padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 5)),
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
              icon: Icon(Icons.speed_rounded, size: 18, color: _showHud ? const Color(0xFF38D9A9) : null),
              onPressed: () => setState(() => _showHud = !_showHud),
            ),
            IconButton(
              icon: Icon(Icons.layers_rounded, size: 18, color: _showPanel ? const Color(0xFF38D9A9) : null),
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
        color: Color(0xFF141820),
        border: Border(right: BorderSide(color: Color(0xFF282E3A))),
      ),
      child: Column(
        children: [
          const SizedBox(height: 8),
          _toolBtn(0, Icons.show_chart_rounded, 'LINE (L)'),
          _toolBtn(1, Icons.polyline_rounded, 'PLINE (PL)'),
          _toolBtn(2, Icons.circle_outlined, 'CIRCLE (C)'),
          _toolBtn(3, Icons.crop_square_rounded, 'RECT (REC)'),
          _toolBtn(4, Icons.straighten_rounded, 'MEASURE (DI)'),
          _toolBtn(5, Icons.delete_outline_rounded, 'ERASE (E)'),
          _toolBtn(6, Icons.pan_tool_alt_rounded, 'PAN (H)'),
        ],
      ),
    );
  }

  Widget _buildViewport() {
    return Stack(
      children: [
        Positioned.fill(
          child: Container(
            key: _canvasKey,
            color: const Color(0xFF12141A),
            child: _textureId == null
                ? const Center(child: Text('Đang khởi tạo Vulkan 2D CAD Viewport...', style: TextStyle(color: Colors.white54)))
                : Texture(textureId: _textureId!, filterQuality: FilterQuality.none),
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
                  color: const Color(0xCC101319),
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: _thermalColor().withValues(alpha: 0.6)),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(width: 8, height: 8, decoration: BoxDecoration(color: _thermalColor(), shape: BoxShape.circle)),
                    const SizedBox(width: 6),
                    Text(
                      'CAD VULKAN · $_thermalTier (${(_headroom * 100).round()}%) · '
                      '${_targetFps}Hz · ${_emaFrameMs.toStringAsFixed(1)}ms · '
                      '$_entities ent · X:${_cx.toStringAsFixed(1)} Y:${_cy.toStringAsFixed(1)} mm',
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
              color: const Color(0xDD151922),
              borderRadius: BorderRadius.circular(20),
              border: Border.all(color: const Color(0xFF333946)),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                _lockPill('Zoom', _lockZoom, () {
                  setState(() => _lockZoom = !_lockZoom);
                  _ch.invokeMethod('setViewportLocks', {'lockZoom': _lockZoom, 'lockFrame': _lockFrame});
                }),
                _lockPill('Khung', _lockFrame, () {
                  setState(() => _lockFrame = !_lockFrame);
                  _ch.invokeMethod('setViewportLocks', {'lockZoom': _lockZoom, 'lockFrame': _lockFrame});
                }),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildLayersPanel() {
    return Container(
      width: 232,
      decoration: const BoxDecoration(
        color: Color(0xFF141820),
        border: Border(left: BorderSide(color: Color(0xFF282E3A))),
      ),
      child: ListView(
        padding: const EdgeInsets.all(10),
        children: [
          const Text('CAD LAYERS', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
          const SizedBox(height: 8),
          ..._layers.map((l) {
            final idx = (l['index'] as num).toInt();
            final active = l['active'] == true;
            final vis = l['visible'] == true;
            return Container(
              margin: const EdgeInsets.only(bottom: 6),
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
              decoration: BoxDecoration(
                color: active ? const Color(0xFF1B3A32) : const Color(0xFF1C212C),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(color: active ? const Color(0xFF38D9A9) : Colors.transparent),
              ),
              child: Row(
                children: [
                  GestureDetector(
                    onTap: () => _ch.invokeMethod('layerAction', {'action': 1, 'index': idx}),
                    child: Icon(
                      vis ? Icons.visibility_rounded : Icons.visibility_off_rounded,
                      size: 16,
                      color: vis ? Colors.white70 : Colors.white24,
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: GestureDetector(
                      onTap: () => _ch.invokeMethod('layerAction', {'action': 0, 'index': idx}),
                      child: Text(l['name'] as String? ?? '0', style: const TextStyle(fontSize: 12)),
                    ),
                  ),
                ],
              ),
            );
          }),
          const Divider(height: 22),
          const Text('LỆNH NHANH', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
          const SizedBox(height: 6),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              ActionChip(label: const Text('L 0,0 100,0', style: TextStyle(fontSize: 11)), onPressed: () => _runCmd('L 0,0 100,0')),
              ActionChip(label: const Text('C 0,0 40', style: TextStyle(fontSize: 11)), onPressed: () => _runCmd('C 0,0 40')),
              ActionChip(label: const Text('REC -40,-30 40,30', style: TextStyle(fontSize: 11)), onPressed: () => _runCmd('REC -40,-30 40,30')),
              ActionChip(label: const Text('CLEAR', style: TextStyle(fontSize: 11)), onPressed: () => _runCmd('CLEAR')),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildCommandBar() {
    return Container(
      height: 44,
      padding: const EdgeInsets.symmetric(horizontal: 10),
      decoration: const BoxDecoration(
        color: Color(0xFF0E1117),
        border: Border(top: BorderSide(color: Color(0xFF282E3A))),
      ),
      child: Row(
        children: [
          const Text('CMD > ', style: TextStyle(fontFamily: 'monospace', fontSize: 12, color: Color(0xFF38D9A9), fontWeight: FontWeight.w700)),
          Expanded(
            flex: 2,
            child: TextField(
              controller: _cmdCtrl,
              style: const TextStyle(fontFamily: 'monospace', fontSize: 12),
              decoration: const InputDecoration(
                isDense: true,
                border: InputBorder.none,
                hintText: 'Nhập lệnh (L 0,0 80,0 | C 0,0 25 | REC 0,0 50,40 | Z | U)...',
                hintStyle: TextStyle(fontSize: 11, color: Colors.white38),
              ),
              onSubmitted: _runCmd,
            ),
          ),
          const VerticalDivider(width: 14, indent: 8, endIndent: 8),
          Expanded(
            flex: 2,
            child: Text(_status, style: const TextStyle(fontSize: 11, fontFamily: 'monospace', color: Colors.white60), overflow: TextOverflow.ellipsis),
          ),
        ],
      ),
    );
  }

  Widget _snapToggle(String label, bool on, VoidCallback onTap) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 3),
      child: FilterChip(
        label: Text(label, style: const TextStyle(fontSize: 10, fontFamily: 'monospace')),
        selected: on,
        visualDensity: VisualDensity.compact,
        onSelected: (_) => onTap(),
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
          _pushOptions();
        },
        borderRadius: BorderRadius.circular(8),
        child: Container(
          width: 40,
          height: 40,
          margin: const EdgeInsets.symmetric(vertical: 3),
          decoration: BoxDecoration(
            color: sel ? const Color(0xFF1B3A32) : Colors.transparent,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: sel ? const Color(0xFF38D9A9) : Colors.transparent),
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
          color: locked ? const Color(0xFF1D6E59) : Colors.transparent,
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
