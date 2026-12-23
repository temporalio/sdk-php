<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentKeyMessageWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $texts = ['a'];

        throw new \LogicException($texts[1]);
    }
}
