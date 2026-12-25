<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateConstant extends MethodBase
{
    protected const NAME = 'fixed';

    #[WorkflowMethod]
    public function run()
    {
        return $this->dispatch();
    }
}
