<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CauseWorkflow
{
    #[WorkflowMethod('Cause')]
    public function run()
    {
        try {
            throw new CauseError('last', 0, new \RuntimeException('first'));
        } catch (CauseError $e) {
            return $e->getPrevious()->getMessage();
        }
    }
}
