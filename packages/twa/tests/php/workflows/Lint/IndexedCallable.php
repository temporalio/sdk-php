<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IndexedCallable
{
    private const READERS = ['clock' => 'mktime', 'length' => 'strlen'];

    #[WorkflowMethod]
    public function run()
    {
        return (self::READERS['clock'])(1);
    }
}
