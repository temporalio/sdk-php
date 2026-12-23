<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TextNumberWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return \sprintf('%d', '007');
    }
}
