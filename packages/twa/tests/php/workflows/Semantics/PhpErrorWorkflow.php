<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PhpErrorWorkflow
{
    #[WorkflowMethod('PhpError')]
    public function run()
    {
        throw new \ArithmeticError('overflow');
    }
}
