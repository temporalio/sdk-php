<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class ForeignQuery
{
    public function go(): int
    {
        return 1;
    }
}

#[WorkflowInterface]
final class ForeignQueryWorkflow
{
    #[WorkflowMethod('ForeignQuery')]
    public function run()
    {
        $handler = new ForeignQuery();
        Workflow::registerQuery('go', $handler->go(...));
        yield Workflow::timer(1);
    }
}
