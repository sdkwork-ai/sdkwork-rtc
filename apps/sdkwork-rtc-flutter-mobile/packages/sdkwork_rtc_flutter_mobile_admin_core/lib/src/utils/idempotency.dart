import 'dart:math';

final Random _idempotencyRandom = Random();

/// Generates a unique Idempotency-Key for one RTC admin command.
String newAdminIdempotencyKey(String scope) {
  final timestamp = DateTime.now().microsecondsSinceEpoch.toRadixString(16);
  final suffix = List<String>.generate(
    8,
    (_) => _idempotencyRandom.nextInt(256).toRadixString(16).padLeft(2, '0'),
  ).join();
  return '$scope-$timestamp-$suffix';
}
