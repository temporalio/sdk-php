<?php

declare(strict_types=1);

namespace App\Rules;

use App\Refused\UnpackingWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class UnpackingViolationsTest
{
    private static function world(): World
    {
        return World::of(UnpackingWorkflow::class)
            ->withArguments('small', 'A', 'B', 10)
            ->withFailures('release', 'closed');
    }

    public function testFailedReleaseFailsTheRevision(): void
    {
        self::world()->assertNever(Run::status('failed'));
    }
}
