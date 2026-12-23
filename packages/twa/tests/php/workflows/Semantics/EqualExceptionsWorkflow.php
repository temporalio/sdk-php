<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EqualExceptionsWorkflow
{
    #[WorkflowMethod('EqualExceptions')]
    public function run()
    {
        try {
            throw new \Exception('x');
        } finally {
            throw new \Exception('x');
        }
    }
}
