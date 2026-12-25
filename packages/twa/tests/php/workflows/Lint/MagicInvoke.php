<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MagicInvoke
{
    #[WorkflowMethod]
    public function run()
    {
        return $this();
    }

    public function __invoke(): int
    {
        return time();
    }
}
