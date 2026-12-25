<?php

declare(strict_types=1);

namespace App\Rules;

use App\Query\CounterWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class QueryRulesTest
{
    private static function world(): World
    {
        return World::of(CounterWorkflow::class)
            ->withSignals('add')
            ->withMaxMessages(2);
    }

    public function testQueryGivesTheCountAtTheEnd(): void
    {
        self::world()->assertWhen(Run::status('completed'), Run::query('count')->equals(2));
    }

    public function testQueryAddsItsArgument(): void
    {
        self::world()->assertReachable(Run::query('plus', 10)->equals(11));
    }
}
