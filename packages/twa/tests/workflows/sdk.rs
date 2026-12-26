pub const SDK: (&str, &str) = (
    "vendor/temporal/sdk/src/Workflow.php",
    "<?php
namespace Temporal;

final class Workflow
{
    public static function now(): int { return time(); }
    public static function log(object $x): void { $x->write(uniqid()); }
    public static function async(callable $task): object { return self::context()->async($task); }
    public static function await(callable|int ...$conditions): object { return new \\stdClass(); }
    public static function sideEffect(callable $value): mixed { return $value(); }
    public static function isReplaying(): bool { return self::context()->isReplaying(); }
    private static function context(): object { return new \\stdClass(); }
}
",
);
