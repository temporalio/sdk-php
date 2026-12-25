<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorParentWorkflow
{
    #[WorkflowMethod('GeneratorParent')]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(GeneratorChildWorkflow::class);
        $result = yield $child->run();

        return 'got ' . $result;
    }
}
