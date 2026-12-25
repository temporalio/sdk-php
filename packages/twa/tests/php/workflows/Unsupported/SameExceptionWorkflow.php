<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SameExceptionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $first = new \Exception('x');
        $second = new \Exception('x');

        return $first === $second;
    }
}
