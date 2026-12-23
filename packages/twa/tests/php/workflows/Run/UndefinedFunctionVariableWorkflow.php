<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UndefinedFunctionVariableWorkflow
{
    #[WorkflowMethod('UndefinedFunctionVariable')]
    public function run()
    {
        $label = 'paid';

        return \similar_text("paid", "pay", $label);
    }
}
