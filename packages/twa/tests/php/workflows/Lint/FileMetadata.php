<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FileMetadata
{
    #[WorkflowMethod]
    public function run()
    {
        filesize('.');
        filemtime('.');
        is_file('.');
        file_exists('.');
        scandir('.');
        glob('.');
        new \DirectoryIterator('.');
        new \FilesystemIterator('.');
    }
}
