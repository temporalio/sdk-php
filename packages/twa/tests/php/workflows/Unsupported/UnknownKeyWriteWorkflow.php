<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownKeyWriteWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $sizes = [2 => 1];
        $sizes[\strlen(\bin2hex('a'))] = 4;

        return $sizes[2] === 1 ? 'x' : 'y';
    }
}
