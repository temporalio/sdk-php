<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownKeyTestWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $sizes = [\strlen(\bin2hex('a')) => 1];

        return isset($sizes[2]) ? 'x' : 'y';
    }
}
