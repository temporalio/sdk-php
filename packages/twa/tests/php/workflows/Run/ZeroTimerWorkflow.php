<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ZeroTimerWorkflow
{
    private bool $signalled = false;

    #[WorkflowMethod('ZeroTimer')]
    public function run(int $seconds)
    {
        yield Workflow::timer($seconds);
        $early = $this->signalled;
        $waited = yield Workflow::awaitWithTimeout($seconds, fn() => $this->signalled);

        return [$early, $waited];
    }

    #[SignalMethod]
    public function poke(): void
    {
        $this->signalled = true;
    }
}
