<?php

declare(strict_types=1);

namespace App\Rules;

use App\UpdateWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Run;
use Temporal\Twa\Update;
use Temporal\Twa\World;

final class UpdateRulesTest
{
    private static function world(): World
    {
        return World::of(UpdateWorkflow::class)
            ->withUpdates('add', [2], [0])
            ->withResults('price', 3, 5)
            ->withFailures('price', 'unknown');
    }

    public function testPriceHasOneOutcome(): void
    {
        $price = Activity::of('price')->with(0);
        self::world()->assertNever($price->completed()->logicalAnd($price->failed()));
    }

    public function testZeroIsNeverAccepted(): void
    {
        self::world()->assertAlways(Update::of('add')->with(0)->accepted()->equals(0));
    }

    public function testValidatorRejectsZero(): void
    {
        self::world()->assertReachable(Update::of('add')->with(0)->rejected()->equals(1));
    }

    public function testUpdateCompletes(): void
    {
        self::world()->assertReachable(Update::of('add')->completed()->equals(1));
    }

    public function testUpdateFails(): void
    {
        self::world()->assertReachable(Update::of('add')->failed()->equals(1));
    }

    public function testTotalIsKnown(): void
    {
        self::world()->assertWhen(Run::status('completed'), Run::result()->oneOf(12, 16, 20));
    }
}
