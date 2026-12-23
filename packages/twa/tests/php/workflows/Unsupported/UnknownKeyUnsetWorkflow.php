<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownKeyUnsetWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $sizes = [2 => 1];
        unset($sizes[\strlen(\bin2hex('a'))]);

        return isset($sizes[2]) ? 'x' : 'y';
    }
}
