import 'package:flutter/material.dart';

import '../models/media_session_view_state.dart';
import '../services/rtc_app_services.dart';
import '../services/rtc_media_runtime.dart';
import '../widgets/media_session_join_panel.dart';

class MediaSessionRoomPage extends StatefulWidget {
  final RtcAppServices services;
  final String sessionId;
  final String participantId;
  final String displayName;
  final ValueChanged<String> onParticipantIdChange;

  const MediaSessionRoomPage({
    super.key,
    required this.services,
    required this.sessionId,
    required this.participantId,
    required this.displayName,
    required this.onParticipantIdChange,
  });

  @override
  State<MediaSessionRoomPage> createState() => _MediaSessionRoomPageState();
}

class _MediaSessionRoomPageState extends State<MediaSessionRoomPage> {
  MediaSessionRoomViewState _state = const MediaSessionRoomViewState();
  RtcMediaRuntimePort? _runtime;
  String _providerKey = 'volcengine';
  String? _actionError;

  @override
  void initState() {
    super.initState();
    _loadSession();
  }

  Future<void> _loadSession() async {
    setState(() {
      _actionError = null;
      _state = _state.copyWith(loading: true, clearError: true);
    });
    try {
      final loadedSession =
          await widget.services.mediaSessions.get(widget.sessionId);
      final profiles = await widget.services.providerProfiles.listActive();
      final profile = widget.services.providerProfiles.resolveProfileForSession(
        profiles,
        loadedSession.providerProfileId,
      );
      final providerAppId = profile?.providerAppId?.trim();
      if (profile == null || providerAppId == null || providerAppId.isEmpty) {
        throw StateError(
          'The media session provider profile is not active or has no provider app ID.',
        );
      }
      final runtime = await createRtcMediaRuntime();
      if (!mounted) {
        return;
      }
      _providerKey = profile.provider;
      _runtime = runtime;
      setState(
        () => _state = _state.copyWith(
          session: loadedSession,
          providerAppId: providerAppId,
          loading: false,
          runtimeMessage: runtime.getStatus().message,
          clearError: true,
        ),
      );
    } catch (error) {
      if (!mounted) {
        return;
      }
      _runtime = null;
      setState(
        () => _state = _state.copyWith(
          loading: false,
          error: error.toString(),
        ),
      );
    }
  }

  Future<void> _handleJoin() async {
    final session = _state.session;
    final runtime = _runtime;
    if (session == null || runtime == null) return;

    setState(() {
      _actionError = null;
      _state = _state.copyWith(joining: true, clearError: true);
    });
    try {
      final token = await widget.services.participantCredentials.issue(
        session.id,
        widget.participantId.trim(),
        reason: 'join',
      );
      final appId = _state.providerAppId;
      if (appId == null || appId.isEmpty) {
        throw StateError(
            'No active provider profile with providerAppId is available.');
      }
      final status = await runtime.join(
        RtcMediaRuntimeJoinInput(
          appId: appId,
          sessionId: session.id,
          roomId: session.roomId,
          participantId: widget.participantId.trim(),
          token: token,
          displayName: widget.displayName,
          providerKey: _providerKey,
        ),
      );
      if (!mounted) {
        return;
      }
      setState(() {
        _state = _state.copyWith(
          joining: false,
          runtimeMessage: status.message,
          clearError: true,
        );
        _actionError = status.connected
            ? null
            : (status.message ?? 'Failed to join media session.');
      });
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() {
        _state = _state.copyWith(joining: false, clearError: true);
        _actionError = error.toString();
      });
    }
  }

  Future<void> _handleLeave() async {
    final runtime = _runtime;
    if (runtime == null) return;
    setState(() => _actionError = null);
    try {
      await runtime.leave();
      if (!mounted) {
        return;
      }
      setState(
        () => _state =
            _state.copyWith(runtimeMessage: runtime.getStatus().message),
      );
    } catch (error) {
      if (!mounted) {
        return;
      }
      setState(() => _actionError = error.toString());
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_state.loading) {
      return const Center(child: CircularProgressIndicator());
    }

    if (_state.error != null) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(_state.error!, style: const TextStyle(color: Colors.red)),
            const SizedBox(height: 12),
            ElevatedButton(
              onPressed: _loadSession,
              child: const Text('Retry'),
            ),
          ],
        ),
      );
    }

    final session = _state.session;
    if (session == null) {
      return const Center(child: Text('Media session not found.'));
    }

    return SingleChildScrollView(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (_actionError != null)
            Padding(
              padding: const EdgeInsets.all(8),
              child: Text(
                _actionError!,
                style: const TextStyle(color: Colors.red),
              ),
            ),
          MediaSessionJoinPanel(
            session: session,
            participantId: widget.participantId,
            providerAppId: _state.providerAppId,
            joining: _state.joining,
            runtimeMessage: _state.runtimeMessage,
            onParticipantIdChange: widget.onParticipantIdChange,
            onJoin: () => _handleJoin(),
            onLeave: () => _handleLeave(),
          ),
        ],
      ),
    );
  }
}
