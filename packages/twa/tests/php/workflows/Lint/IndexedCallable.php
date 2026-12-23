<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IndexedCallable
{
    private const READERS = ['env' => 'getenv', 'length' => 'strlen'];

    #[WorkflowMethod]
    public function run()
    {
        return (self::READERS['env'])('HOME');
    }
}
