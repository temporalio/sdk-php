<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MagicString
{
    #[WorkflowMethod]
    public function run()
    {
        return (string) $this;
    }

    public function __toString(): string
    {
        return (string) time();
    }
}
