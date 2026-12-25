<?php

declare(strict_types=1);

namespace App\Rules;

use App\UpdateWorkflow;
use Temporal\Twa\Update;
use Temporal\Twa\World;

final class UpdateViolationsTest
{
    private static function world(): World
    {
        return World::of(UpdateWorkflow::class)
            ->withUpdates('add', [2], [0])
            ->withResults('price', 3, 5)
            ->withFailures('price', 'unknown');
    }

    public function testUpdateNeverGivesTwenty(): void
    {
        self::world()->assertNever(Update::of('add')->completedWith(20)->greaterThan(0));
    }
}
