<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicSleepWorkflow
{
    private UpdatableTimer $timer;

    public function __construct()
    {
        $this->timer = new UpdatableTimer();
    }

    #[WorkflowMethod('DynamicSleep')]
    public function execute(int $wakeUpTime)
    {
        yield $this->timer->sleepUntil($wakeUpTime);

        return $this->timer->getWakeUpTime();
    }

    #[SignalMethod]
    public function updateWakeUpTime(int $wakeUpTime): void
    {
        $this->timer->updateWakeUpTime($wakeUpTime);
    }
}
