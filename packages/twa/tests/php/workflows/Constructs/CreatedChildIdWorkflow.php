<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CreatedChildIdWorkflow
{
    private array $log = [];

    #[WorkflowMethod]
    public function run(string $name)
    {
        $child = Workflow::newUntypedChildWorkflowStub(
            'Child',
            ChildWorkflowOptions::new()
                ->withWorkflowId(ChildId::of($name)->toString())
                ->withTaskQueue($this->queue($name))
                ->withNamespace(Workflow::getInfo()->namespace),
        );
        $result = yield $child->execute([$name], 'string');

        return [$result, $this->log];
    }

    private function queue(string $name): string
    {
        $this->log[] = $name;

        return 'queue';
    }
}
