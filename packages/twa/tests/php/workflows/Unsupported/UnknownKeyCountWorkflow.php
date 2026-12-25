<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownKeyCountWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $sizes = [\strlen(\bin2hex('a')) => 1, 2 => 5];

        return \count($sizes) === 1 ? 'x' : 'y';
    }
}
