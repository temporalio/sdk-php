<?php

declare(strict_types=1);

namespace App\Rules;

use App\Refused\UnpackingWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class UnpackingRulesTest
{
    private static function world(): World
    {
        return World::of(UnpackingWorkflow::class)
            ->withArguments('small', 'A', 'B', 10)
            ->withFailures('deposit', 'closed');
    }

    public function testCompletedTransferMovesTheAmount(): void
    {
        self::world()->assertWhen(Run::status('completed'), Run::property('moved')->equals(10));
    }
}
