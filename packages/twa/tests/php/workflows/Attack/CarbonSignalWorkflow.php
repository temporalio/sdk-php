<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CarbonSignalWorkflow
{
    private $day = null;

    #[SignalMethod]
    public function delay(): void
    {
        $this->day->addDays(5);
    }

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $this->day = \Carbon\Carbon::parse('2026-01-01');
        if ($this->day->dayOfYear > 3) {
            return;
        }
        yield $shop->label();
        if ($this->day->dayOfYear > 3) {
            yield $shop->ship();
        }
    }
}
