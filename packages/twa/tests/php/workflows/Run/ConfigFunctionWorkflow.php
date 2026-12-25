<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConfigFunctionWorkflow
{
    private mixed $timeout = null;

    #[WorkflowMethod('ConfigFunction')]
    public function run(string $key)
    {
        $this->timeout = config('workflow.timeout');
        $name = config($key);

        return 'done';
    }
}
