<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MagicRead
{
    #[WorkflowMethod]
    public function run()
    {
        return $this->missing;
    }

    public function __get(string $name): int
    {
        return time();
    }
}
