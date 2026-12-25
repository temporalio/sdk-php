<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownKeyReadWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $sizes = [2 => 1];

        return ($sizes[\strlen(\bin2hex('a'))] ?? 0) === 1 ? 'x' : 'y';
    }
}
