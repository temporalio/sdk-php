<?php

declare(strict_types=1);

namespace App\Rules;

use App\ContinueAsNewWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class ContinueAsNewRulesTest
{
    private static function world(): World
    {
        return World::of(ContinueAsNewWorkflow::class)
            ->withArguments('last', 2, 2)
            ->withArguments('more', 1, 2);
    }

    public function testSomePageContinues(): void
    {
        self::world()->assertReachable(Run::status('continued'));
    }

    public function testLastPageDoesNotContinue(): void
    {
        self::world()->onlyArguments('last')->assertNever(Run::status('continued'));
    }

    public function testNextRunGetsTheNextPage(): void
    {
        self::world()->assertWhen(Run::status('continued'), Run::continuation('0')->equals(2));
    }
}
