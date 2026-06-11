# Cutaway

A system for inspecting the inner workings of a system.

# What are the goals?

The goal of this project is to create tooling, infrastructure and UI to make software systems more transparent and easier to understand.

Rather than relying on outdated documentation, the idea is to inspect the actual running system, and extract not only the structure and architecture but also runtime information, in order to better understand how the system works.

# How is this achieved?

The live system is queried at runtime, and this information is presented to the user in various ways depending on use case. Queries and visualizations may include:

1. What are the components and how do they interact?
2. How are these components configured?
3. What are the runtime metrics of these components?
4. What tasks are being run?
