<?php

declare(strict_types=1);

namespace Example\Messages;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Broken
{
    private bool $received = false;

    #[WorkflowMethod]
    public function run()
    {
        throw new \Error('broken');
    }

    #[SignalMethod]
    public function deliver(Box $box): void
    {
        $box->open();
        $this->received = true;
    }
}
