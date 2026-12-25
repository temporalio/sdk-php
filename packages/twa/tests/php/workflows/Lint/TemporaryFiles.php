<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TemporaryFiles
{
    #[WorkflowMethod]
    public function run()
    {
        tempnam('/tmp', 'job');
        tmpfile();
        new \SplFileObject('state');
        new \SplTempFileObject();
        new \PDO('sqlite:state.sqlite');
        new \mysqli();
    }
}
