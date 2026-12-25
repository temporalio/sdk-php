<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitWorkflow
{
    #[WorkflowMethod]
    public function run($approved)
    {
        $label = Shop::activities()->label();
        yield Workflow::await(fn() => $approved);
        yield Shop::activities()->ship();
        yield $label;
    }
}
