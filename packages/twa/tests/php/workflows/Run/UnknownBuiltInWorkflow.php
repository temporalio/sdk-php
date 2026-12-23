<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownBuiltInWorkflow
{
    #[WorkflowMethod('UnknownBuiltIn')]
    public function run()
    {
        $label = 'paid';

        return \ucfirst($label);
    }
}
