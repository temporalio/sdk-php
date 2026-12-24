<?php

declare(strict_types=1);

namespace App\Timers;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimeoutWorkflow
{
    private bool $ready = false;

    #[WorkflowMethod('Timeout')]
    public function run(int $timer, int $timeout)
    {
        Workflow::async(function () use ($timer) {
            yield Workflow::timer($timer);
            $this->ready = true;
        });
        $inTime = yield Workflow::awaitWithTimeout($timeout, fn() => $this->ready);

        return $inTime ? 'ready' : 'late';
    }
}
