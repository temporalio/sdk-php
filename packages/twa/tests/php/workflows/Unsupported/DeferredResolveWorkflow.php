<?php

declare(strict_types=1);

namespace App\Unsupported;

use React\Promise\Deferred;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DeferredResolveWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $deferred = new Deferred();
        $deferred->resolve(Workflow::timer(1));

        yield $deferred->promise();
    }
}
