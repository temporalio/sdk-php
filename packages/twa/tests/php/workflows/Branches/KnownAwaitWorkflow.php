<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownAwaitWorkflow
{
    private $order = null;

    private $ready = null;

    #[SignalMethod]
    public function replace()
    {
        $this->order = yield Shop::activities()->order();
    }

    #[SignalMethod]
    public function prepare()
    {
        $this->ready = yield Shop::activities()->order();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->order || $this->ready);
    }
}
