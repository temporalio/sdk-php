<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FinallyWorkflow
{
    #[WorkflowMethod('Finally')]
    public function run()
    {
        try {
            throw new \RuntimeException('first');
        } finally {
            throw new \LogicException('second');
        }
    }
}
