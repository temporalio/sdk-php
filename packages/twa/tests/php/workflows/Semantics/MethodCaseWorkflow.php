<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MethodCaseWorkflow extends MethodCaseBase
{
    use MethodCaseTrait;

    #[WorkflowMethod('MethodCase')]
    public function run()
    {
        return $this->number();
    }
}
