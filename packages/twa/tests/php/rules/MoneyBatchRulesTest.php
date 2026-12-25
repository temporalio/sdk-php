<?php

declare(strict_types=1);

namespace App\Rules;

use App\MoneyBatchWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Value;
use Temporal\Twa\World;

final class MoneyBatchRulesTest
{
    public function testDepositGetsTheBalance(): void
    {
        World::of(MoneyBatchWorkflow::class)
            ->withArguments('one', 'bank', 1)
            ->withSignals('withdraw', ['A', 'ref-1', 10])
            ->assertWhen(Activity::of('deposit')->started(), Activity::of('deposit')->calledWith('bank', Value::any(), 10));
    }
}
