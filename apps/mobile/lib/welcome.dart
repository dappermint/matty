import 'package:lucide_icons_flutter/lucide_icons.dart';
import 'package:material_ui/material_ui.dart';

import 'core.dart';
import 'parts.dart';
import 'sign_in.dart';

/// What Matty is, for someone who has no server in it yet.
class const WelcomeScreen({super.key}) extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    final text = TextTheme.of(context);
    final quiet = ColorScheme.of(context).onSurfaceVariant;
    return Screen(
      // Where Home has the team.
      appBar: AppBar(
        title: Row(
          spacing: 10,
          children: [
            const MattyMark(size: 32),
            Flexible(child: Text('Matty', style: text.titleLarge)),
          ],
        ),
      ),
      body: SafeArea(
        top: false,
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 480),
            child: Column(
              crossAxisAlignment: .stretch,
              children: [
                Expanded(
                  child: Center(
                    child: SingleChildScrollView(
                      padding: const .fromLTRB(16, 8, 16, 24),
                      child: Column(
                        crossAxisAlignment: .stretch,
                        children: [
                          // The words come first when they need the room.
                          if (MediaQuery.heightOf(context) > 600 &&
                              MediaQuery.textScalerOf(context).scale(1) < 1.5) ...[
                            const _Glimpse(),
                            const SizedBox(height: 32),
                          ],
                          Semantics(
                            header: true,
                            // Any larger and the first word breaks in two.
                            child: MediaQuery.withClampedTextScaling(
                              maxScaleFactor: 1.8,
                              child: Text('Mattermost on your phone', style: text.headlineMedium),
                            ),
                          ),
                          const SizedBox(height: 8),
                          Text(
                            'Works with your team’s own server.',
                            style: text.bodyLarge!.copyWith(color: quiet),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
                Padding(
                  padding: const .fromLTRB(16, 8, 16, 8),
                  child: Column(
                    crossAxisAlignment: .stretch,
                    spacing: 8,
                    children: [
                      FilledButton(
                        onPressed: () => Navigator.push(
                          context,
                          MaterialPageRoute<void>(builder: (_) => const ServerScreen()),
                        ),
                        child: const Text('Connect to your server', textAlign: .center),
                      ),
                      TextButton(
                        onPressed: Core.read(context).openDemo,
                        child: const Text('Try the demo', textAlign: .center),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Matty's mark, the two arches of `packaging/icons`.
class const MattyMark({super.key, required final double size}) extends StatelessWidget {
  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: CustomPaint(
      size: .square(size),
      painter: _MarkPainter(dark: Theme.brightnessOf(context) == .dark),
    ),
  );
}

class _MarkPainter({required final bool dark}) extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    // The arches are 68 wide and 44 high in the icon.
    canvas
      ..scale(size.width / 68)
      ..translate(0, 12);
    Path arch(double left) => Path()
      ..addRRect(
        RRect.fromLTRBAndCorners(
          left,
          0,
          left + 44,
          44,
          topLeft: const .circular(22),
          topRight: const .circular(22),
        ),
      );
    final (first, second) = (arch(0), arch(24));
    void fill(Path path, Color color) => canvas.drawPath(path, Paint()..color = color);
    fill(first, dark ? const Color(0xff5c76ff) : const Color(0xff3d5afe));
    fill(second, dark ? const Color(0xffff5c86) : const Color(0xffff4f7b));
    fill(
      .combine(.intersect, first, second),
      dark ? const Color(0xffff96ff) : const Color(0xff3d1c7a),
    );
  }

  @override
  bool shouldRepaint(_MarkPainter old) => old.dark != dark;
}

/// A picture of a channel, as the app shows one. Everything in it is made up.
class const _Glimpse() extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    final colors = ColorScheme.of(context);
    final text = TextTheme.of(context);
    final quiet = text.bodySmall!.copyWith(color: colors.onSurfaceVariant);

    Widget message(String name, String time, String words, Color color, {Widget? below}) => Padding(
      padding: const .fromLTRB(16, 14, 16, 2),
      child: Row(
        crossAxisAlignment: .start,
        spacing: 10,
        children: [
          CircleAvatar(
            radius: 18,
            backgroundColor: color,
            child: Text(
              initials(name),
              style: const TextStyle(fontSize: 13, fontWeight: .w600, color: Colors.white),
            ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: .start,
              children: [
                Row(
                  crossAxisAlignment: .baseline,
                  textBaseline: .alphabetic,
                  spacing: 8,
                  children: [
                    Flexible(
                      child: Text(name, style: text.bodyLarge!.copyWith(fontWeight: .w600)),
                    ),
                    Text(time, style: quiet),
                  ],
                ),
                Text(words, style: text.bodyLarge),
                ?below,
              ],
            ),
          ),
        ],
      ),
    );

    return ExcludeSemantics(
      // A picture, so its text does not grow.
      child: MediaQuery.withNoTextScaling(
        child: Container(
          decoration: ShapeDecoration(
            shape: RoundedSuperellipseBorder(
              borderRadius: const .all(.circular(20)),
              side: BorderSide(color: colors.outlineVariant),
            ),
          ),
          child: Column(
            crossAxisAlignment: .stretch,
            children: [
              Padding(
                padding: const .fromLTRB(16, 12, 16, 12),
                child: Row(
                  spacing: 8,
                  children: [
                    Icon(LucideIcons.hash, size: 20, color: colors.onSurfaceVariant),
                    Expanded(child: Text('Launch', style: text.titleMedium)),
                    Icon(LucideIcons.users, size: 16, color: colors.onSurfaceVariant),
                    Text('12', style: quiet),
                  ],
                ),
              ),
              const Divider(),
              message(
                'Priya Rao',
                '9:12 AM',
                'The new build is ready to try.',
                const Color(0xffc93a77),
                below: Padding(
                  padding: const .only(top: 7),
                  child: Container(
                    height: 30,
                    padding: const .symmetric(horizontal: 10),
                    decoration: ShapeDecoration(
                      color: colors.surfaceContainer,
                      shape: StadiumBorder(side: BorderSide(color: colors.primary)),
                    ),
                    child: Row(
                      mainAxisSize: .min,
                      spacing: 6,
                      children: [
                        const Text('🎉', style: TextStyle(fontSize: 14)),
                        Text('4', style: text.labelLarge!.copyWith(color: colors.primary)),
                      ],
                    ),
                  ),
                ),
              ),
              message(
                'Theo Berg',
                '9:15 AM',
                'Works well here. Shipping it today.',
                const Color(0xff2f63d8),
              ),
              Padding(
                padding: const .fromLTRB(16, 16, 16, 16),
                child: Container(
                  height: 44,
                  alignment: .centerLeft,
                  padding: const .symmetric(horizontal: 16),
                  decoration: ShapeDecoration(
                    color: colors.surfaceContainer,
                    shape: const StadiumBorder(),
                  ),
                  child: Text(
                    'Message Launch',
                    style: text.bodyLarge!.copyWith(color: colors.onSurfaceVariant),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
