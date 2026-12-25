<?php

declare(strict_types=1);

namespace App\Rules;

use App\MediaBatchWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Message;
use Temporal\Twa\Value;
use Temporal\Twa\World;

final class MediaBatchViolationsTest
{
    private static function world(): World
    {
        return World::of(MediaBatchWorkflow::class)
            ->withArguments('two', 'bank', 2)
            ->withSignals('validate', ['A', 'ref-1', 10], ['B', 'ref-2', 5])
            ->withMaxMessages(2);
    }

    public function testOneValidationForEachReference(): void
    {
        $twice = static fn(string $reference) => Activity::of('validate')->with(Value::any(), $reference, Value::any())->calls()->greaterThan(1);
        self::world()->assertNever($twice('ref-1')->logicalOr($twice('ref-2')));
    }

    public function testTwoSignalsWithOneReferenceValidateOnce(): void
    {
        $twoSignals = Message::of('validate')->with(Value::any(), 'ref-1', Value::any())->received()->equals(2);
        self::world()->assertNever($twoSignals->logicalAnd(Activity::of('validate')->calls()->greaterThan(1)));
    }
}
