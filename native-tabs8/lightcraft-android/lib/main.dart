import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  runApp(const LightCraftS8App());
}

class LightCraftS8App extends StatelessWidget {
  const LightCraftS8App({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'LightCraft S8',
      debugShowCheckedModeBanner: false,
      theme: ThemeData.dark().copyWith(
        scaffoldBackgroundColor: const Color(0xFF121418),
        colorScheme: const ColorScheme.dark(
          primary: Color(0xFF42C2FF),
          secondary: Color(0xFFFFB74D),
          surface: Color(0xFF1A1D24),
        ),
        sliderTheme: const SliderThemeData(
          trackHeight: 3,
          thumbShape: RoundSliderThumbShape(enabledThumbRadius: 7),
        ),
      ),
      home: const LightCraftWorkspace(),
    );
  }
}

class LightCraftWorkspace extends StatefulWidget {
  const LightCraftWorkspace({super.key});

  @override
  State<LightCraftWorkspace> createState() => _LightCraftWorkspaceState();
}

class _LightCraftWorkspaceState extends State<LightCraftWorkspace> {
  static const _ch = MethodChannel('com.craftstudio.tabs8.lightcraft/engine');
  final GlobalKey _canvasKey = GlobalKey();

  int? _textureId;
  double _exposure = 0, _contrast = 0, _highlights = 0, _shadows = 0, _whites = 0, _blacks = 0;
  double _temp = 0, _tint = 0, _vibrance = 0, _saturation = 0, _vignette = 0, _grain = 0;
  int _preset = 0;
  bool _splitCompare = false;
  double _splitPos = 0.5;

  bool _lockZoom = false;
  bool _lockFrame = false;
  int _powerProfile = 1;
  bool _showPanel = true;
  bool _showHud = true;

  String _thermalTier = 'COOL';
  double _headroom = 0.12;
  int _targetFps = 120;
  double _renderScale = 1.0;
  int _threads = 6;
  double _emaFrameMs = 2.5;
  List<int> _histR = List.filled(32, 0);
  List<int> _histG = List.filled(32, 0);
  List<int> _histB = List.filled(32, 0);

  double _lastScale = 1.0;
  Offset _lastFocal = Offset.zero;
  Timer? _telemetryTimer;

  static const _presetNames = [
    'Gốc',
    'Portra 400',
    'Classic Chrome',
    'CineStill 800T',
    'HP5 B&W',
    'Teal & Orange',
  ];

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _initCanvas());
    _telemetryTimer = Timer.periodic(const Duration(milliseconds: 600), (_) => _pollTelemetry());
  }

  @override
  void dispose() {
    _telemetryTimer?.cancel();
    super.dispose();
  }

  Future<void> _initCanvas() async {
    final size = _measurePx();
    try {
      final id = await _ch.invokeMethod<int>('createCanvas', {'width': size.$1, 'height': size.$2});
      if (mounted && id != null && id >= 0) {
        setState(() => _textureId = id);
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

  Future<void> _syncResize() async {
    if (_textureId == null) return;
    final size = _measurePx();
    try {
      await _ch.invokeMethod('resizeCanvas', {'width': size.$1, 'height': size.$2});
    } catch (_) {}
  }

  Future<void> _pushDevelop({bool updateHist = false}) async {
    try {
      await _ch.invokeMethod('setDevelop', {
        'exposure': _exposure,
        'contrast': _contrast,
        'highlights': _highlights,
        'shadows': _shadows,
        'whites': _whites,
        'blacks': _blacks,
        'temp': _temp,
        'tint': _tint,
        'vibrance': _vibrance,
        'saturation': _saturation,
        'vignette': _vignette,
        'grain': _grain,
        'splitEnabled': _splitCompare,
        'splitPos': _splitPos,
        'updateHist': updateHist,
      });
      if (updateHist) await _pollTelemetry();
    } catch (_) {}
  }

  Future<void> _applyPreset(int idx) async {
    setState(() => _preset = idx);
    try {
      await _ch.invokeMethod('applyPreset', {'preset': idx});
      await _pollTelemetry(syncSliders: true);
    } catch (_) {}
  }

  Future<void> _pollTelemetry({bool syncSliders = false}) async {
    if (_textureId == null) return;
    try {
      final raw = await _ch.invokeMethod<String>('getTelemetry');
      if (raw == null || !mounted) return;
      final m = jsonDecode(raw) as Map<String, dynamic>;
      final newScale = (m['renderScale'] as num?)?.toDouble() ?? 1.0;
      final scaleChanged = (newScale - _renderScale).abs() > 0.04;
      setState(() {
        _thermalTier = (m['thermalTier'] as String?) ?? 'COOL';
        _headroom = (m['headroom'] as num?)?.toDouble() ?? 0.12;
        _targetFps = (m['targetFps'] as num?)?.toInt() ?? 120;
        _renderScale = newScale;
        _threads = (m['threads'] as num?)?.toInt() ?? 6;
        _emaFrameMs = (m['emaFrameMs'] as num?)?.toDouble() ?? 0.0;
        _histR = ((m['histR'] as List?) ?? []).map((e) => (e as num).toInt()).toList();
        _histG = ((m['histG'] as List?) ?? []).map((e) => (e as num).toInt()).toList();
        _histB = ((m['histB'] as List?) ?? []).map((e) => (e as num).toInt()).toList();
        if (syncSliders) {
          _exposure = (m['exposure'] as num?)?.toDouble() ?? 0;
          _contrast = (m['contrast'] as num?)?.toDouble() ?? 0;
          _highlights = (m['highlights'] as num?)?.toDouble() ?? 0;
          _shadows = (m['shadows'] as num?)?.toDouble() ?? 0;
          _whites = (m['whites'] as num?)?.toDouble() ?? 0;
          _blacks = (m['blacks'] as num?)?.toDouble() ?? 0;
          _temp = (m['temp'] as num?)?.toDouble() ?? 0;
          _tint = (m['tint'] as num?)?.toDouble() ?? 0;
          _vibrance = (m['vibrance'] as num?)?.toDouble() ?? 0;
          _saturation = (m['saturation'] as num?)?.toDouble() ?? 0;
          _vignette = (m['vignette'] as num?)?.toDouble() ?? 0;
          _grain = (m['grain'] as num?)?.toDouble() ?? 0;
        }
      });
      if (scaleChanged) await _syncResize();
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
    WidgetsBinding.instance.addPostFrameCallback((_) => _syncResize());
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            _buildTopBar(),
            Expanded(
              child: Row(
                children: [
                  Expanded(child: _buildViewport()),
                  if (_showPanel) _buildDevelopPanel(),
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
        color: Color(0xFF181B22),
        border: Border(bottom: BorderSide(color: Color(0xFF2B303B))),
      ),
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Row(
          children: [
            const Icon(Icons.photo_filter_rounded, size: 18, color: Color(0xFF42C2FF)),
            const SizedBox(width: 6),
            const Text('LightCraft S8', style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13)),
            const SizedBox(width: 10),
            _chipBtn(Icons.folder_open_rounded, 'Mở ảnh', () async {
              final ok = await _ch.invokeMethod<bool>('importPhotoSaf');
              if (ok == true) await _pollTelemetry();
            }),
            const SizedBox(width: 6),
            _chipBtn(Icons.save_alt_rounded, 'Xuất JPG', () async {
              final ok = await _ch.invokeMethod<bool>('exportJpegSaf');
              if (mounted && ok == true) {
                ScaffoldMessenger.of(context).showSnackBar(
                  const SnackBar(content: Text('Đã xuất ảnh JPEG full-res qua SAF'), duration: Duration(seconds: 2)),
                );
              }
            }),
            const SizedBox(width: 6),
            _chipBtn(
              Icons.compare_rounded,
              _splitCompare ? 'So sánh: BẬT' : 'Trước/Sau',
              () {
                setState(() => _splitCompare = !_splitCompare);
                _pushDevelop();
              },
              active: _splitCompare,
            ),
            IconButton(
              tooltip: 'Fit viewport',
              icon: const Icon(Icons.center_focus_strong_rounded, size: 18),
              onPressed: () => _ch.invokeMethod('resetViewport'),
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
              icon: Icon(Icons.speed_rounded, size: 18, color: _showHud ? const Color(0xFF42C2FF) : null),
              onPressed: () => setState(() => _showHud = !_showHud),
            ),
            IconButton(
              icon: Icon(Icons.tune_rounded, size: 18, color: _showPanel ? const Color(0xFF42C2FF) : null),
              onPressed: () => setState(() => _showPanel = !_showPanel),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildViewport() {
    return Stack(
      children: [
        Positioned.fill(
          child: GestureDetector(
            onScaleStart: (d) {
              _lastScale = 1.0;
              _lastFocal = d.focalPoint;
            },
            onScaleUpdate: (d) {
              final dpr = MediaQuery.of(context).devicePixelRatio * _renderScale;
              final delta = d.focalPoint - _lastFocal;
              final ratio = d.scale / _lastScale;
              _lastFocal = d.focalPoint;
              _lastScale = d.scale;
              _ch.invokeMethod('viewportGesture', {
                'dx': delta.dx * dpr,
                'dy': delta.dy * dpr,
                'scale': ratio.clamp(0.75, 1.35),
              });
            },
            child: Container(
              key: _canvasKey,
              color: const Color(0xFF121418),
              child: _textureId == null
                  ? const Center(child: Text('Đang khởi tạo Vulkan WGSL Develop...', style: TextStyle(color: Colors.white54)))
                  : Texture(textureId: _textureId!, filterQuality: FilterQuality.medium),
            ),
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
                  color: const Color(0xCC121418),
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: _thermalColor().withValues(alpha: 0.6)),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(width: 8, height: 8, decoration: BoxDecoration(color: _thermalColor(), shape: BoxShape.circle)),
                    const SizedBox(width: 6),
                    Text(
                      'WGSL VULKAN · $_thermalTier (${(_headroom * 100).round()}%) · '
                      '${_targetFps}Hz · ${_emaFrameMs.toStringAsFixed(1)}ms · '
                      '${(_renderScale * 100).round()}% · ${_threads}T',
                      style: const TextStyle(fontSize: 11, fontFamily: 'monospace', color: Colors.white70),
                    ),
                  ],
                ),
              ),
            ),
          ),
        if (_splitCompare)
          Positioned(
            bottom: 52,
            left: 20,
            right: 20,
            child: Slider(
              value: _splitPos,
              onChanged: (v) {
                setState(() => _splitPos = v);
                _pushDevelop();
              },
            ),
          ),
        Positioned(
          left: 10,
          bottom: 10,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
            decoration: BoxDecoration(
              color: const Color(0xDD181B22),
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

  Widget _buildDevelopPanel() {
    return Container(
      width: 288,
      decoration: const BoxDecoration(
        color: Color(0xFF181B22),
        border: Border(left: BorderSide(color: Color(0xFF2B303B))),
      ),
      child: ListView(
        padding: const EdgeInsets.all(10),
        children: [
          // Live RGB Histogram painted in Flutter 120Hz
          Container(
            height: 76,
            padding: const EdgeInsets.all(6),
            decoration: BoxDecoration(
              color: const Color(0xFF111318),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: const Color(0xFF2B303B)),
            ),
            child: CustomPaint(
              painter: _RgbHistogramPainter(_histR, _histG, _histB),
              size: const Size(double.infinity, 64),
            ),
          ),
          const SizedBox(height: 10),
          Row(
            children: [
              const Text('FILM PRESETS', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
              const Spacer(),
              TextButton(
                onPressed: () => _applyPreset(0),
                style: TextButton.styleFrom(visualDensity: VisualDensity.compact),
                child: const Text('Reset', style: TextStyle(fontSize: 11)),
              ),
            ],
          ),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: List.generate(_presetNames.length, (i) {
              return ChoiceChip(
                label: Text(_presetNames[i], style: const TextStyle(fontSize: 11)),
                selected: _preset == i,
                visualDensity: VisualDensity.compact,
                onSelected: (_) => _applyPreset(i),
              );
            }),
          ),
          const Divider(height: 20),
          const Text('LIGHT', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
          _devSlider('Exposure', _exposure, -3.0, 3.0, (v) => _exposure = v),
          _devSlider('Contrast', _contrast, -1.0, 1.0, (v) => _contrast = v),
          _devSlider('Highlights', _highlights, -1.0, 1.0, (v) => _highlights = v),
          _devSlider('Shadows', _shadows, -1.0, 1.0, (v) => _shadows = v),
          _devSlider('Whites', _whites, -1.0, 1.0, (v) => _whites = v),
          _devSlider('Blacks', _blacks, -1.0, 1.0, (v) => _blacks = v),
          const Divider(height: 18),
          const Text('COLOR & FILM', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: Colors.white54)),
          _devSlider('Temp', _temp, -1.0, 1.0, (v) => _temp = v),
          _devSlider('Tint', _tint, -1.0, 1.0, (v) => _tint = v),
          _devSlider('Vibrance', _vibrance, -1.0, 1.0, (v) => _vibrance = v),
          _devSlider('Saturation', _saturation, -1.0, 1.0, (v) => _saturation = v),
          _devSlider('Vignette', _vignette, -1.0, 1.0, (v) => _vignette = v),
          _devSlider('Film Grain', _grain, 0.0, 1.0, (v) => _grain = v),
        ],
      ),
    );
  }

  Widget _devSlider(String label, double val, double min, double max, void Function(double) setter) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Text(label, style: const TextStyle(fontSize: 12, color: Colors.white70)),
            const Spacer(),
            Text(val.toStringAsFixed(2), style: const TextStyle(fontSize: 11, fontFamily: 'monospace', color: Colors.white54)),
          ],
        ),
        Slider(
          value: val.clamp(min, max),
          min: min,
          max: max,
          onChanged: (v) {
            setState(() => setter(v));
            _pushDevelop(updateHist: false); // Zero CPU histogram work while scrubbing 120Hz GPU shader!
          },
          onChangeEnd: (_) => _pushDevelop(updateHist: true),
        ),
      ],
    );
  }

  Widget _chipBtn(IconData icon, String label, VoidCallback onTap, {bool active = false}) {
    return TextButton.icon(
      onPressed: onTap,
      icon: Icon(icon, size: 15),
      label: Text(label, style: const TextStyle(fontSize: 12)),
      style: TextButton.styleFrom(
        backgroundColor: active ? const Color(0xFF284266) : const Color(0xFF242833),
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
}

class _RgbHistogramPainter extends CustomPainter {
  final List<int> r, g, b;
  _RgbHistogramPainter(this.r, this.g, this.b);

  @override
  void paint(Canvas canvas, Size size) {
    if (r.isEmpty) return;
    int maxV = 1;
    for (var i = 0; i < r.length; i++) {
      maxV = math.max(maxV, math.max(r[i], math.max(g[i], b[i])));
    }
    _drawChannel(canvas, size, r, maxV, const Color(0x66FF5252));
    _drawChannel(canvas, size, g, maxV, const Color(0x6669F0AE));
    _drawChannel(canvas, size, b, maxV, const Color(0x6640C4FF));
  }

  void _drawChannel(Canvas canvas, Size size, List<int> bins, int maxV, Color col) {
    final path = Path()..moveTo(0, size.height);
    final step = size.width / (bins.length - 1).clamp(1, 64);
    for (var i = 0; i < bins.length; i++) {
      final y = size.height - (bins[i] / maxV) * size.height;
      path.lineTo(i * step, y);
    }
    path
      ..lineTo(size.width, size.height)
      ..close();
    canvas.drawPath(path, Paint()..color = col);
  }

  @override
  bool shouldRepaint(covariant _RgbHistogramPainter old) => true;
}
