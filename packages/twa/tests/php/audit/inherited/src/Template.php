<?php

declare(strict_types=1);

namespace Example\Inherited;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
abstract class Template
{
    #[WorkflowMethod]
    public function run()
    {
        return 1;
    }
}
