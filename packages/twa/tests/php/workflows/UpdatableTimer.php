<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;

final class UpdatableTimer
{
    private int $wakeUpTime = 0;
    private bool $wakeUpTimeUpdated = false;

    public function sleepUntil(int $wakeUpTime)
    {
        $this->wakeUpTime = $wakeUpTime;
        while (true) {
            $this->wakeUpTimeUpdated = false;
            $interval = $this->wakeUpTime - Workflow::now()->getTimestamp();
            if (!yield Workflow::awaitWithTimeout($interval, fn() => $this->wakeUpTimeUpdated)) {
                break;
            }
        }
    }

    public function updateWakeUpTime(int $wakeUpTime): void
    {
        $this->wakeUpTime = $wakeUpTime;
        $this->wakeUpTimeUpdated = true;
    }

    public function getWakeUpTime(): int
    {
        return $this->wakeUpTime;
    }
}
