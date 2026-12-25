import 'package:lucide_icons_flutter/lucide_icons.dart';
import 'package:material_ui/material_ui.dart';

import 'core.dart';
import 'src/rust/api/rows.dart';

const _standard = SendPriority(level: .standard, ack: false);

String _level(SendLevel level) => switch (level) {
  .standard => 'Standard',
  .important => 'Important',
  .urgent => 'Urgent',
};

/// How a message is marked: Urgent · Acknowledgement requested.
String priorityWords(SendPriority priority) => [
  if (priority.level != .standard) _level(priority.level),
  if (priority.ack) 'Acknowledgement requested',
].join(' · ');

/// Asks how the message being written in a channel is marked.
Future<void> choosePriority(BuildContext context, String channelId) async {
  final core = Core.read(context);
  final chosen = await showModalBottomSheet<SendPriority>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    sheetAnimationStyle: MediaQuery.reduceMotionOf(context) ? .noAnimation : null,
    builder: (_) => _PrioritySheet(
      core.priorities[channelId] ?? _standard,
      asksAck: core.me?.canAskAck ?? false,
    ),
  );
  if (chosen != null && context.mounted) {
    core.prioritize(channelId, chosen == _standard ? null : chosen);
  }
}

class const _PrioritySheet(final SendPriority chosen, {required final bool asksAck})
    extends StatefulWidget {
  @override
  State<_PrioritySheet> createState() => _PrioritySheetState();
}

class _PrioritySheetState extends State<_PrioritySheet> {
  late SendLevel _chosen = widget.chosen.level;
  late bool _ack = widget.chosen.ack;

  @override
  Widget build(BuildContext context) {
    final text = TextTheme.of(context);
    return SafeArea(
      child: SingleChildScrollView(
        padding: const .only(top: 20, bottom: 16),
        child: Column(
          mainAxisSize: .min,
          crossAxisAlignment: .stretch,
          children: [
            Padding(
              padding: const .fromLTRB(20, 0, 20, 8),
              child: Semantics(
                header: true,
                child: Text('Message priority', style: text.titleMedium),
              ),
            ),
            for (final level in SendLevel.values)
              ListTile(
                minTileHeight: 52,
                contentPadding: const .symmetric(horizontal: 20),
                selected: level == _chosen,
                title: Text(_level(level), style: text.bodyLarge),
                trailing: level == _chosen ? const Icon(LucideIcons.check, size: 20) : null,
                onTap: () => setState(() => _chosen = level),
              ),
            if (widget.asksAck) ...[
              const Divider(),
              SwitchListTile.adaptive(
                contentPadding: const .symmetric(horizontal: 20),
                value: _ack,
                onChanged: (ack) => setState(() => _ack = ack),
                title: const Text('Request acknowledgement'),
                subtitle: const Text('Those who read it can say that they have.'),
              ),
            ],
            Padding(
              padding: const .fromLTRB(20, 12, 20, 0),
              child: FilledButton(
                onPressed: () => Navigator.pop(context, SendPriority(level: _chosen, ack: _ack)),
                child: const Text('Done'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Above the message being written in a channel: how it is marked, to change it
/// or take it off.
class const PriorityTag(final String channelId, final SendPriority priority, {super.key})
    extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    final colors = ColorScheme.of(context);
    final color = priority.level == .urgent ? colors.error : colors.primary;
    return Row(
      children: [
        Expanded(
          child: Semantics(
            button: true,
            child: InkWell(
              onTap: () => choosePriority(context, channelId),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: Row(
                  spacing: 8,
                  children: [
                    const SizedBox(width: 4),
                    Icon(
                      priority.level == .urgent
                          ? LucideIcons.triangleAlert
                          : LucideIcons.circleAlert,
                      size: 16,
                      color: color,
                    ),
                    Expanded(
                      child: Text(
                        priorityWords(priority),
                        maxLines: 2,
                        overflow: .ellipsis,
                        style: TextTheme.of(context).bodySmall!
                            .copyWith(color: color, fontWeight: .w600),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
        IconButton(
          tooltip: 'Remove priority',
          onPressed: () => Core.read(context).prioritize(channelId, null),
          icon: Icon(LucideIcons.x, size: 20, color: colors.onSurfaceVariant),
        ),
      ],
    );
  }
}
