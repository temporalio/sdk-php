<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PrivateShadowWorkflow extends PrivateShadowBase
{
    public int $value = 7;

    #[WorkflowMethod]
    public function run()
    {
        return $this->base();
    }
}
