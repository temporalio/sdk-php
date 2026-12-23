<?php

declare(strict_types=1);

namespace Example\Found;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
interface Marked
{
    #[WorkflowMethod]
    public function run();
}
