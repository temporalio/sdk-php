<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NoisyWorkflow
{
    private bool $done = false;

    #[WorkflowMethod('Noisy')]
    public function run()
    {
        \fwrite(\STDOUT, "started\n");
        yield Workflow::await(fn() => $this->done);

        return 'done';
    }

    #[SignalMethod]
    public function finish(): void
    {
        echo "finish\n";
        \file_put_contents('php://stdout', "{\"commands\":[]}\n");
        \fwrite(\STDERR, "finish\n");
        \trigger_error('a notice of the workflow', \E_USER_NOTICE);
        $this->done = true;
    }
}
