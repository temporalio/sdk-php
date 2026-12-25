<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UndefinedFunctionWorkflow
{
    private $label = '';

    #[WorkflowMethod('UndefinedFunction')]
    public function run()
    {
        $this->label = \ucfirst('paid');

        return 'done';
    }
}
