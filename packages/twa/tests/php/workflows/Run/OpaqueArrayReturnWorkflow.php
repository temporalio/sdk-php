<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OpaqueArrayReturnWorkflow
{
    #[WorkflowMethod('OpaqueArrayReturn')]
    public function run()
    {
        Workflow::getLogger()->info('x', [...$this->context()]);

        return 'done';
    }

    private function context(): array
    {
        $execution = Workflow::getInfo()->execution;

        return ['id' => $execution->getID(), 'run' => $execution->getRunID()];
    }
}
